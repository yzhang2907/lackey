# Install on Linux
> 🌐 [中文](install-linux.zh.md)

> 📚 Docs set: [README](../README.md) · **Install on Linux** · [Install on macOS](install-macos.md)

There is no package to download yet, so build Lackey from the source code.

---

## 1. Build from source

### 1.1 Install the tools

Get Rust from [rustup.rs](https://rustup.rs). Use Node.js 22.12 or later. Then install the system libraries.

Arch and CachyOS:

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 libayatana-appindicator librsvg xdotool
```

Debian and Ubuntu:

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

Fedora:

```sh
sudo dnf install webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel
sudo dnf group install c-development
```

### 1.2 Allow access to the device

Linux only lets the root user talk to the receiver. This rule gives access to your user account too. You only need to add it once. Run these commands in the Lackey folder:

```sh
sudo cp packaging/linux/70-lackey.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Unplug the receiver and plug it in again.

### 1.3 Build and start the app

Build the `ui` folder first, because it becomes part of the app.

```sh
cd ui
npm install
npm run build
cd ..
cargo build --release -p lackey-app
./target/release/lackey-app
```

When you get new code, run the same commands again.

## 2. Move from HaloKey

Lackey keeps its settings in its own folder. If you used HaloKey before, quit both apps and copy your settings:

```sh
mkdir -p ~/.config/lackey
cp ~/.config/halokey/*.json ~/.config/lackey/
```

This replaces any settings that you already made in Lackey. Do not run Lackey and HaloKey at the same time, because each press then counts twice.

## 3. If something does not work

| Problem | What to do |
|---|---|
| Lackey cannot find the receiver | Run `cargo run -p lackey-cli -- list`. If the list is empty, check that you added the rule and plugged the receiver in again |
| You cannot see the tray icon | On GNOME, you may need an extension to show tray icons. On other desktops, check that the appindicator library is installed |
| App switching does not find an app | On Wayland, Lackey only finds apps that run through XWayland |
| Each press counts twice | Two copies of Lackey are running, or HaloKey is running too. Quit one of them |
