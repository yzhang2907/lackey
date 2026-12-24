# 在 Linux 上安装
> 🌐 [English](install-linux.md)

> 📚 文档集：[README](../README.zh.md) · **在 Linux 上安装** · [在 macOS 上安装](install-macos.zh.md)

还没有可以下载的软件包，所以请从源代码编译 Lackey。

---

## 1. 从源代码编译

### 1.1 安装工具

从 [rustup.rs](https://rustup.rs) 安装 Rust。Node.js 要用 22.12 或更高版本。然后安装系统库。

Arch 和 CachyOS：

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 libayatana-appindicator librsvg xdotool
```

Debian 和 Ubuntu：

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

Fedora：

```sh
sudo dnf install webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel
sudo dnf group install c-development
```

### 1.2 允许访问设备

Linux 默认只让 root 用户访问接收器。这条规则让你的用户也能访问。只需要添加一次。在 Lackey 文件夹里运行：

```sh
sudo cp packaging/linux/70-lackey.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

拔下接收器，再重新插上。

### 1.3 编译并启动应用

先编译 `ui` 文件夹，因为它会成为应用的一部分。

```sh
cd ui
npm install
npm run build
cd ..
cargo build --release -p lackey-app
./target/release/lackey-app
```

以后拿到新代码，再运行一遍同样的命令。

## 2. 从 HaloKey 换过来

Lackey 把设置保存在自己的文件夹里。如果你以前用 HaloKey，请先退出这两个应用，再复制设置：

```sh
mkdir -p ~/.config/lackey
cp ~/.config/halokey/*.json ~/.config/lackey/
```

这会替换你在 Lackey 里已有的设置。不要同时运行 Lackey 和 HaloKey，否则每次按键都会算两次。

## 3. 如果有问题

| 问题 | 怎么做 |
|---|---|
| Lackey 找不到接收器 | 运行 `cargo run -p lackey-cli -- list`。如果列表是空的，检查有没有添加规则，有没有重新插上接收器 |
| 看不到托盘图标 | 在 GNOME 上，可能要装一个扩展才能显示托盘图标。在其他桌面上，检查有没有安装 appindicator 库 |
| 切换应用时找不到某个应用 | 在 Wayland 上，Lackey 只能找到通过 XWayland 运行的应用 |
| 每次按键都算两次 | 有两个 Lackey 在运行，或者 HaloKey 也在运行。退出其中一个 |
