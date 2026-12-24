# Install on Linux
> 🌐 [中文](install-linux.zh.md)

> 📚 Docs set: [README](../README.md) · **Install on Linux** · [Install on macOS](install-macos.md)

If you use Debian or Ubuntu, install the package. If you use another system, build HaloKey from the source code.

---

## 1. Debian and Ubuntu

1. Download the `.deb` file from the [Releases page](https://github.com/jiangzhuo/halokey/releases). There is one for x86_64 and one for arm64.
2. Install it with `sudo apt install ./halokey_*.deb`.
3. Unplug the receiver and plug it in again.

The package installs everything that HaloKey needs. You can skip the next section.

## 2. Build from source

### 2.1 Install the tools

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

### 2.2 Allow access to the device

Linux only lets the root user talk to the receiver. This rule gives access to your user account too. You only need to add it once. Run these commands in the HaloKey folder:

```sh
sudo cp packaging/linux/70-halokey.rules /etc/udev/rules.d/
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
cargo build --release -p halokey-app
./target/release/halokey-app
```

When you get new code, run the same commands again.

## 3. If something does not work

| Problem | What to do |
|---|---|
| HaloKey cannot find the receiver | Run `cargo run -p halokey-cli -- list`. If the list is empty, check that you added the rule and plugged the receiver in again |
| You cannot see the tray icon | On GNOME, you may need an extension to show tray icons. On other desktops, check that the appindicator library is installed |
| App switching does not find an app | On Wayland, HaloKey only finds apps that run through XWayland |
| Each press counts twice | Two copies of HaloKey are running. Quit one of them |
