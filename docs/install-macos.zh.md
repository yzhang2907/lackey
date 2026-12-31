# 在 macOS 上安装
> 🌐 [English](install-macos.md)

> 📚 文档集：[README](../README.zh.md) · [在 Linux 上安装](install-linux.zh.md) · **在 macOS 上安装**

按键和旋钮在 macOS 上可以用。光环和鼠标输出还没有测试。

---

## 1. 下载应用

从[最新版本](https://github.com/yzhang2907/lackey/releases/latest)下载 `.dmg` 文件。Apple 芯片的 Mac 选 `aarch64`，Intel 处理器的 Mac 选 `x64`。

## 2. 安装应用

1. 打开 `.dmg` 文件，把 Lackey 拖进"应用程序"文件夹。
2. 打开 Lackey。第一次打开时 macOS 会拦住它，因为 Apple 没有检查过这个应用。
3. 打开"系统设置 > 隐私与安全性"，点击"仍要打开"。
4. Lackey 请求"辅助功能"权限时，请允许。它需要这个权限来发送按键和鼠标点击。
5. 等几秒钟，然后按一下设备上的按键。

Lackey 显示在菜单栏里，不在程序坞里。

## 3. 如果更新后按键没有反应

每次安装新版本或重新编译应用后都会这样。

1. 打开"系统设置 > 隐私与安全性 > 辅助功能"。
2. 从列表里移除 Lackey。
3. 再把它加回去。

## 4. 从源代码编译

从 [rustup.rs](https://rustup.rs) 安装 Rust 1.94 或更高版本，并安装 Node.js 22.12 或更高版本。运行 `xcode-select --install` 安装 Xcode 命令行工具。然后在 Lackey 文件夹里运行：

```sh
cargo install tauri-cli --version "=2.13.1" --locked
cd ui
npm install
cd ../apps/lackey
cargo tauri build --bundles dmg
```

`.dmg` 文件在 `target/release/bundle/dmg/` 里。
