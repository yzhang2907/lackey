# Install on macOS
> 🌐 [中文](install-macos.zh.md)

> 📚 Docs set: [README](../README.md) · [Install on Linux](install-linux.md) · **Install on macOS**

Lackey builds on macOS, but nobody has tested it with a real device yet.

---

## 1. Install the app

1. Download the `.dmg` file from the [Releases page](https://github.com/yzhang2907/lackey/releases). There is one for Apple silicon and one for Intel.
2. Open the file and drag Lackey into Applications.
3. Open Lackey. macOS blocks it the first time, because Apple has not checked the app.
4. Go to System Settings > Privacy & Security and click Open Anyway.
5. When Lackey asks for Accessibility permission, allow it. Lackey needs this permission to send keys and mouse clicks.
6. Wait a few seconds, then press a key on the device.

Lackey appears in the menu bar, not in the Dock.

## 2. If the keys stop working after an update

This can happen when you update from version 0.1.1 or earlier. It also happens each time you build the app yourself.

1. Go to System Settings > Privacy & Security > Accessibility.
2. Remove Lackey from the list.
3. Add it again.

## 3. Build from source

Install Rust from [rustup.rs](https://rustup.rs) and Node.js 22.12 or later. Run `xcode-select --install` to get the Xcode command line tools. Then run these commands in the Lackey folder:

```sh
cargo install tauri-cli --version "=2.12.3" --locked
cd ui
npm install
cd ../apps/lackey
cargo tauri build --bundles dmg
```

The `.dmg` file goes into `target/release/bundle/dmg/`. If the build stops because `TAURI_SIGNING_PRIVATE_KEY` is not set, add `--no-sign` to the last command.
