# 在 Linux 上安装
> 🌐 [English](install-linux.md)

> 📚 文档集：[README](../README.zh.md) · **在 Linux 上安装** · [在 macOS 上安装](install-macos.zh.md)

在 Debian 和 Ubuntu 上，请安装软件包。在其他系统上，请从源代码编译 Lackey。

---

## 1. 在 Debian 或 Ubuntu 上安装软件包

从[最新版本](https://github.com/yzhang2907/lackey/releases/latest)下载 `.deb` 文件。大多数电脑选 `amd64`，ARM 处理器选 `arm64`。然后在文件所在的文件夹里运行：

```sh
sudo apt install ./lackey_*.deb
```

软件包还会添加一条规则，让你的用户可以访问接收器。拔下接收器，再重新插上，然后从应用菜单启动 Lackey。

## 2. 从源代码编译

### 2.1 安装工具

从 [rustup.rs](https://rustup.rs) 安装 Rust 1.94 或更高版本。Node.js 也需要 22.12 或更高版本。然后安装系统库。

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

Linux 默认只让 root 用户访问接收器。下面的规则让你的用户也能访问，只需要添加一次。在 Lackey 文件夹里运行：

```sh
sudo cp packaging/linux/70-lackey.rules /etc/udev/rules.d/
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
cargo build --release --bin lackey-app
./target/release/lackey-app
```

以后更新了代码，再运行一遍同样的命令。

## 3. 从 HaloKey 换过来

Lackey 把设置保存在自己的文件夹里。如果你以前用 HaloKey，请先退出这两个应用，再复制设置：

```sh
mkdir -p ~/.config/lackey
cp ~/.config/halokey/*.json ~/.config/lackey/
```

这会替换你在 Lackey 里已有的设置。不要同时运行 Lackey 和 HaloKey，否则每次按键都会算两次。

## 4. 如果有问题

| 问题 | 怎么做 |
|---|---|
| Lackey 找不到接收器 | 运行 `cargo run --bin lackey -- list`。如果列表是空的，检查有没有添加规则，添加后有没有重新插拔接收器 |
| 看不到托盘图标 | 在 GNOME 上，可能要装一个扩展才能显示托盘图标。在其他桌面上，检查有没有安装 appindicator 库 |
| 切换应用时找不到某个应用 | 在 Wayland 上，Lackey 只能找到通过 XWayland 运行的应用 |
| 每次按键都算两次 | 有两个 Lackey 在运行，或者 HaloKey 也在运行。退出其中一个 |
