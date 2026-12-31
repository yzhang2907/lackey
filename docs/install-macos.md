# Install on macOS
> 🌐 [中文](install-macos.zh.md)

> 📚 Docs set: [README](../README.md) · [Install on Linux](install-linux.md) · **Install on macOS**

The keys and the knob work on macOS. The halo and mouse output have not been tested yet.

---

## 1. Download the app

Get the `.dmg` file from the [latest release](https://github.com/yzhang2907/lackey/releases/latest). Choose `aarch64` for a Mac with Apple silicon, or `x64` for a Mac with an Intel processor.

## 2. Install the app

1. Open the `.dmg` file and drag Lackey into Applications.
2. Open Lackey. macOS blocks it the first time, because Apple has not checked the app.
3. Go to System Settings > Privacy & Security and click Open Anyway.
4. When Lackey asks for Accessibility permission, allow it. Lackey needs this permission to send keys and mouse clicks.
5. Wait a few seconds, then press a key on the device.

Lackey appears in the menu bar, not in the Dock.

## 3. If the keys stop working after an update

This happens each time you install a new version or build the app again.

1. Go to System Settings > Privacy & Security > Accessibility.
2. Remove Lackey from the list.
3. Add it again.

## 4. Build from source

Install Node.js 22.12 or later, and Rust 1.94 or later from [rustup.rs](https://rustup.rs). Run `xcode-select --install` to get the Xcode command line tools. Then run these commands in the Lackey folder:

```sh
cargo install tauri-cli --version "=2.13.1" --locked
cd ui
npm install
cd ../apps/lackey
cargo tauri build --bundles dmg
```

The `.dmg` file goes into `target/release/bundle/dmg/`.
