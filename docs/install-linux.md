# Install on Linux
> 🌐 [中文](install-linux.zh.md)

> 📚 Docs set: [README](../README.md) · **Install on Linux** · [Install on macOS](install-macos.md)

On Debian and Ubuntu, install the package. On other systems, build Lackey from the source code.

---

## 1. Install the package on Debian or Ubuntu

Download the `.deb` file from the [latest release](https://github.com/yzhang2907/lackey/releases/latest). Choose `amd64` for most computers, or `arm64` for an ARM processor. Then run this command in the folder that contains the file:

```sh
sudo apt install ./lackey_*.deb
```

The package also adds a rule that gives your user account access to the receiver. Unplug the receiver and plug it in again, then start Lackey from the application menu.

## 2. Build from source

### 2.1 Install the tools

Install Node.js 22.12 or later, and Rust 1.94 or later from [rustup.rs](https://rustup.rs). Then install the system libraries.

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

### 2.2 Allow access to the device

By default, Linux lets only the root user talk to the receiver. The rule below gives your user account access too. You only need to add it once. Run these commands in the Lackey folder:

```sh
sudo cp packaging/linux/70-lackey.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Unplug the receiver and plug it in again.

### 2.3 Build and start the app

Build the `ui` folder first, because it becomes part of the app.

```sh
cd ui
npm install
npm run build
cd ..
cargo build --release --bin lackey-app
./target/release/lackey-app
```

When you get new code, run the same commands again.

## 3. Move from HaloKey

Lackey keeps its settings in its own folder. If you used HaloKey before, quit both apps and copy your settings:

```sh
mkdir -p ~/.config/lackey
cp ~/.config/halokey/*.json ~/.config/lackey/
```

This replaces any settings that you already made in Lackey. Do not run Lackey and HaloKey at the same time, because each press then counts twice.

## 4. If something does not work

| Problem | What to do |
|---|---|
| Lackey cannot find the receiver | Run `cargo run --bin lackey -- list`. If the list is empty, check that you added the rule and plugged the receiver in again |
| You cannot see the tray icon | On GNOME, you may need an extension to show tray icons. On other desktops, check that the appindicator library is installed |
| App switching does not find an app | On Wayland, Lackey only finds apps that run through XWayland |
| Each press counts twice | Two copies of Lackey are running, or HaloKey is running too. Quit one of them |
