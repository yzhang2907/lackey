# 04 · Releasing
> 🌐 [中文](04-releasing.zh.md)

> 📚 Docs set: [README](../README.md) · [01 Architecture](01-architecture.md) · [02 Protocol Notes](02-protocol-notes.md) · [03 Configuration Format](03-config-format.md) · **04 Releasing**

This page is for maintainers. It explains how to publish a new version. Lackey has not published one yet.

---

## 1. Publish a version

1. Change the version in `apps/lackey/tauri.conf.json` and in the root `Cargo.toml`, under `[workspace.package]`. The two versions must match.
2. Commit the change.
3. Push a tag named `vX.Y.Z`. The release job fails if the tag does not match both versions.
4. Wait for CI. It builds the packages and opens a draft release on GitHub.
5. Check the draft, then publish it.

CI builds these packages:

| System | Packages | Processors |
|---|---|---|
| Linux | `.deb` | x86_64, arm64 |
| macOS | `.app`, `.dmg` | x86_64, arm64 |
| Windows | NSIS, MSI | x86_64 |

There is no AppImage, because an AppImage cannot install the udev rule.

## 2. Build a package on your computer

Install the Tauri command line tool, then run one of these commands in `apps/lackey`:

```sh
cargo tauri build --bundles deb
cargo tauri build --bundles dmg
```

The packages go into `target/release/bundle/`.

## 3. macOS signing

CI does not sign macOS builds with a certificate, and Apple does not notarize the app. After each new version, a macOS user must remove Lackey from the Accessibility list and add it again. A certificate of our own would fix this.

## 4. Updates are off

Lackey does not look for updates. The code is still there, but the update key in `apps/lackey/tauri.conf.json` belongs to HaloKey. To turn updates on:

1. Create a new key with `cargo tauri signer generate`. Keep the private key safe. If you lose it, installed copies cannot update again.
2. Put the public key in `plugins.updater.pubkey` in `apps/lackey/tauri.conf.json`, and set `bundle.createUpdaterArtifacts` to `true`.
3. Set `UPDATES_ENABLED` to `true` in `apps/lackey/src/update.rs`.
4. Change the release job so that it signs the packages, collects the `.sig` files and the macOS `.app.tar.gz` files, and creates `latest.json` with `tools/make_latest_json.py`. The HaloKey release job shows how.
