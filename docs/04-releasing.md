# 04 · Releasing
> 🌐 [中文](04-releasing.zh.md)

> 📚 Docs set: [README](../README.md) · [01 Architecture](01-architecture.md) · [02 Protocol Notes](02-protocol-notes.md) · [03 Configuration Format](03-config-format.md) · **04 Releasing**

This page is for maintainers. It explains how to publish a new version, and how installed copies get it.

---

## 1. Publish a version

1. Change the version in `apps/halokey/tauri.conf.json` and in the root `Cargo.toml`, under `[workspace.package]`. The two versions must match.
2. Commit the change.
3. Push a tag named `vX.Y.Z`. The release job fails if the tag does not match both versions.
4. Wait for CI. It builds the packages, creates `latest.json` and opens a draft release on GitHub.
5. Check the draft, then publish it. Users do not get the update until you publish.

CI builds these packages:

| System | Packages | Processors |
|---|---|---|
| Linux | `.deb` | x86_64, arm64 |
| macOS | `.app`, `.dmg` | x86_64, arm64 |
| Windows | NSIS, MSI | x86_64 |

There is no AppImage, because an AppImage cannot install the udev rule.

## 2. Build a package on your computer

Install the Tauri command line tool, then run one of these commands in `apps/halokey`:

```sh
cargo tauri build --bundles deb --no-sign
cargo tauri build --bundles dmg
```

The packages go into `target/release/bundle/`. If a build stops because `TAURI_SIGNING_PRIVATE_KEY` is not set, add `--no-sign`. This skips the update signature, which you do not need for your own use.

## 3. macOS certificate

CI signs macOS builds with HaloKey's own certificate. It is not an Apple Developer ID, and Apple does not notarize the app. The certificate is in the repository secrets `MACOS_SIGNING_CERT` and `MACOS_SIGNING_CERT_PASSWORD`.

Do not replace this certificate. macOS ties the Accessibility permission to it, so a new certificate makes every macOS user grant the permission again. The release job checks the certificate's SHA-1 and fails if it changes.

Version 0.1.1 and earlier did not use this certificate. After an update from one of those versions, the old permission still looks enabled but no longer works. The user must remove HaloKey from the Accessibility list and add it again. Apps that you build yourself need the same step after every build.

## 4. How updates work

- An installed copy reads `https://github.com/jiangzhuo/halokey/releases/latest/download/latest.json` 30 seconds after it starts, and then every 6 hours.
- It shows one notification for each new version. The update also appears in the tray menu and on the Settings page.
- When the user agrees, HaloKey downloads the update, checks its signature, installs it and restarts.
- On Linux, the system asks for the administrator password. If the user cancels, it may ask once more and then report that the install failed.
- A copy that runs from the build folder never looks for updates.
- A version from before the updater existed must be updated by hand once.
