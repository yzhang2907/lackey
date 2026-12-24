# Install on macOS
> 🌐 [中文](install-macos.zh.md)

> 📚 Docs set: [README](../README.md) · [Install on Linux](install-linux.md) · **Install on macOS**

Lackey builds on macOS, but nobody has tested it with a real device yet.

---

## 1. Build the app

There is no app to download yet, so build it from the source code.

Install Rust from [rustup.rs](https://rustup.rs) and Node.js 22.12 or later. Run `xcode-select --install` to get the Xcode command line tools. Then run these commands in the Lackey folder:

```sh
cargo install tauri-cli --version "=2.12.3" --locked
cd ui
npm install
cd ../apps/lackey
cargo tauri build --bundles dmg
```

The `.dmg` file goes into `target/release/bundle/dmg/`.

## 2. Install the app

1. Open the `.dmg` file and drag Lackey into Applications.
2. Open Lackey. macOS blocks it the first time, because Apple has not checked the app.
3. Go to System Settings > Privacy & Security and click Open Anyway.
4. When Lackey asks for Accessibility permission, allow it. Lackey needs this permission to send keys and mouse clicks.
5. Wait a few seconds, then press a key on the device.

Lackey appears in the menu bar, not in the Dock.

## 3. If the keys stop working after an update

This happens each time you build the app again.

1. Go to System Settings > Privacy & Security > Accessibility.
2. Remove Lackey from the list.
3. Add it again.
