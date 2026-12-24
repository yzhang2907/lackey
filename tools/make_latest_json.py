#!/usr/bin/env python3
"""Generate the Tauri updater manifest latest.json from signed release artifacts.

The updater validates the whole file before comparing versions, so one missing platform would block updates on
every platform; a missing platform or signature is therefore always an error. When the signing key does not match
the public key in tauri.conf.json, tauri-cli only prints a warning, but every client would reject the update, so that fails here too.
Uses only the standard library (Python >= 3.11).
"""
import argparse
import base64
import binascii
import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO_URL = "https://github.com/jiangzhuo/halokey"
PRODUCT_NAMES = ("HaloKey", "halokey")

# Platform key -> artifact file name regex (keys are the updater's {os}-{arch}-{installer})
PLATFORMS = {
    "linux-x86_64-deb": r"_amd64\.deb$",
    "linux-aarch64-deb": r"_arm64\.deb$",
    "darwin-aarch64-app": r"_aarch64\.app\.tar\.gz$",
    "darwin-x86_64-app": r"_x64\.app\.tar\.gz$",
    "windows-x86_64-nsis": r"_x64-setup\.exe$",
    "windows-x86_64-msi": r"_x64_en-US\.msi$",
}


def check_version(requested: str, conf_version: str, cargo_version: str) -> str:
    """Require the requested version (without a leading v), tauri.conf.json and Cargo.toml to agree."""
    version = requested.removeprefix("v")
    if not (version == conf_version == cargo_version):
        raise ValueError(
            f"version mismatch: requested {version!r}, tauri.conf.json {conf_version!r}, "
            f"Cargo.toml {cargo_version!r}"
        )
    return version


def _minisign_line2(encoded: str, size: int) -> bytes:
    """Tauri's public key and .sig files are both minisign text, base64-encoded once more as a whole.
    Decoding the outer layer gives the text; its line 2 is base64 again and must decode to `size` bytes:
    public key 42 = algorithm 2 + key ID 8 + public key 32; signature 74 = algorithm 2 + key ID 8 + signature 64.
    Same format as minisign-verify's `PublicKey::decode` / `Signature::decode`."""
    try:
        lines = base64.b64decode(encoded.strip(), validate=True).decode("utf-8").splitlines()
        if len(lines) < 2:
            raise ValueError(f"only {len(lines)} line(s)")
        raw = base64.b64decode(lines[1].strip(), validate=True)
    except (binascii.Error, UnicodeDecodeError) as e:
        raise ValueError(f"not base64-encoded minisign text ({e})") from e
    if len(raw) != size:
        raise ValueError(f"line 2 should be {size} bytes, got {len(raw)}")
    return raw


def format_key_id(key_id: bytes) -> str:
    """Same as minisign: an 8-byte little-endian integer as 16 uppercase hex digits."""
    return f"{int.from_bytes(key_id, 'little'):016X}"


def pubkey_key_id(pubkey: str) -> bytes:
    """Key ID of plugins.updater.pubkey in tauri.conf.json (bytes 2..10 of the binary in line 2)."""
    try:
        raw = _minisign_line2(pubkey, 42)
    except ValueError as e:
        raise ValueError(f"cannot parse plugins.updater.pubkey in tauri.conf.json: {e}") from e
    if raw[:2] != b"Ed":
        raise ValueError(f"unsupported public key algorithm in tauri.conf.json: {raw[:2]!r}")
    return raw[2:10]


def signature_key_id(signature: str) -> bytes:
    """ID of the key that made the signature in a .sig file (bytes 2..10 of the binary in line 2)."""
    raw = _minisign_line2(signature, 74)
    if raw[:2] not in (b"Ed", b"ED"):
        raise ValueError(f"unsupported signature algorithm: {raw[:2]!r}")
    return raw[2:10]


def build_manifest(version: str, artifacts: Path, pubkey: str) -> dict:
    """Find the single artifact and its .sig for each platform, and check that every signature was made by the key matching `pubkey`;
    anything missing, ambiguous or signed with another key is collected and raised as one ValueError."""
    expected = pubkey_key_id(pubkey)
    # Only accept artifacts whose file name starts with the current version, so leftovers of old versions are not used by mistake.
    # The file name prefix follows productName: HaloKey on macOS / Windows; Linux deb package names must be lowercase, so halokey there.
    prefixes = tuple(f"{name}_{version}_" for name in PRODUCT_NAMES)
    names = sorted(
        p.name for p in artifacts.iterdir() if p.is_file() and p.name.startswith(prefixes)
    )
    platforms = {}
    problems = []
    for key, pattern in PLATFORMS.items():
        matches = [n for n in names if re.search(pattern, n)]
        if len(matches) != 1:
            problems.append(f"{key}: expected exactly 1 file matching {pattern!r}, got {matches}")
            continue
        name = matches[0]
        sig = artifacts / f"{name}.sig"
        if not sig.is_file():
            problems.append(f"{key}: missing signature file {name}.sig")
            continue
        signature = sig.read_text()
        try:
            key_id = signature_key_id(signature)
        except ValueError as e:
            problems.append(f"{key}: cannot parse signature file {name}.sig: {e}")
            continue
        if key_id != expected:
            problems.append(
                f"{key}: {name}.sig was signed with key {format_key_id(key_id)}, which does not match "
                f"the public key {format_key_id(expected)} in tauri.conf.json (clients would reject this update)"
            )
            continue
        platforms[key] = {
            "url": f"{REPO_URL}/releases/download/v{version}/{name}",
            "signature": signature,
        }
    if problems:
        raise ValueError("cannot generate latest.json:\n  " + "\n  ".join(problems))
    return {"version": version, "platforms": platforms}


def read_tauri_conf() -> dict:
    return json.loads((ROOT / "apps/halokey/tauri.conf.json").read_text())


def read_versions() -> tuple[str, str]:
    conf = read_tauri_conf()["version"]
    with (ROOT / "Cargo.toml").open("rb") as f:
        cargo = tomllib.load(f)["workspace"]["package"]["version"]
    return conf, cargo


def read_pubkey() -> str:
    """The update public key built into the app (clients verify signatures with it)."""
    return read_tauri_conf()["plugins"]["updater"]["pubkey"]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--artifacts", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    group = ap.add_mutually_exclusive_group(required=True)
    group.add_argument("--tag", help="release tag, e.g. v0.2.0")
    group.add_argument("--version-from-conf", action="store_true")
    args = ap.parse_args()
    try:
        conf, cargo = read_versions()
        requested = conf if args.version_from_conf else args.tag
        version = check_version(requested, conf, cargo)
        manifest = build_manifest(version, args.artifacts, read_pubkey())
    except (ValueError, OSError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    args.out.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
