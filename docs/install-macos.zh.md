# 在 macOS 上安装
> 🌐 [English](install-macos.md)

> 📚 文档集：[README](../README.zh.md) · [在 Linux 上安装](install-linux.zh.md) · **在 macOS 上安装**

HaloKey 能在 macOS 上编译，但还没有人用真机测试过。

---

## 1. 安装应用

1. 从 [Releases 页面](https://github.com/jiangzhuo/halokey/releases)下载 `.dmg` 文件。Apple 芯片和 Intel 各有一个。
2. 打开文件，把 HaloKey 拖进"应用程序"。
3. 打开 HaloKey。第一次打开时 macOS 会拦住它，因为 Apple 没有检查过这个应用。
4. 打开"系统设置 > 隐私与安全性"，点击"仍要打开"。
5. HaloKey 请求"辅助功能"权限时，请允许。它需要这个权限来发送按键和鼠标点击。
6. 等几秒钟，然后按一下设备上的按键。

HaloKey 显示在菜单栏里，不在程序坞里。

## 2. 如果更新后按键没有反应

从 0.1.1 或更早的版本更新时，可能会这样。自己编译应用时，每次编译后也会这样。

1. 打开"系统设置 > 隐私与安全性 > 辅助功能"。
2. 从列表里移除 HaloKey。
3. 再把它加回去。

## 3. 从源代码编译

从 [rustup.rs](https://rustup.rs) 安装 Rust，并安装 Node.js 22.12 或更高版本。运行 `xcode-select --install` 安装 Xcode 命令行工具。然后在 HaloKey 文件夹里运行：

```sh
cargo install tauri-cli --version "=2.12.3" --locked
cd ui
npm install
cd ../apps/halokey
cargo tauri build --bundles dmg
```

`.dmg` 文件在 `target/release/bundle/dmg/` 里。如果编译因为没有设置 `TAURI_SIGNING_PRIVATE_KEY` 而停止，在最后一条命令后面加上 `--no-sign`。
