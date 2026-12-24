# 在 Linux 上安装
> 🌐 [English](install-linux.md)

> 📚 文档集：[README](../README.zh.md) · **在 Linux 上安装** · [在 macOS 上安装](install-macos.zh.md)

如果你用 Debian 或 Ubuntu，直接安装软件包。如果你用别的系统，请从源代码编译 HaloKey。

---

## 1. Debian 和 Ubuntu

1. 从 [Releases 页面](https://github.com/jiangzhuo/halokey/releases)下载 `.deb` 文件。x86_64 和 arm64 各有一个。
2. 用 `sudo apt install ./halokey_*.deb` 安装。
3. 拔下接收器，再重新插上。

软件包会装好 HaloKey 需要的所有东西。你可以跳过下一节。

## 2. 从源代码编译

### 2.1 安装工具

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

### 2.2 允许访问设备

Linux 默认只让 root 用户访问接收器。这条规则让你的用户也能访问。只需要添加一次。在 HaloKey 文件夹里运行：

```sh
sudo cp packaging/linux/70-halokey.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

拔下接收器，再重新插上。

### 2.3 编译并启动应用

先编译 `ui` 文件夹，因为它会成为应用的一部分。

```sh
cd ui
npm install
npm run build
cd ..
cargo build --release -p halokey-app
./target/release/halokey-app
```

以后拿到新代码，再运行一遍同样的命令。

## 3. 如果有问题

| 问题 | 怎么做 |
|---|---|
| HaloKey 找不到接收器 | 运行 `cargo run -p halokey-cli -- list`。如果列表是空的，检查有没有添加规则，有没有重新插上接收器 |
| 看不到托盘图标 | 在 GNOME 上，可能要装一个扩展才能显示托盘图标。在其他桌面上，检查有没有安装 appindicator 库 |
| 切换应用时找不到某个应用 | 在 Wayland 上，HaloKey 只能找到通过 XWayland 运行的应用 |
| 每次按键都算两次 | 有两个 HaloKey 在运行。退出其中一个 |
