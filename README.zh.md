<div align="center">

<img src="apps/lackey/icons/128x128@2x.png" alt="" width="112">

# Lackey

**让 Ulanzi Vibe Key 听你的。**

三个按键、旋钮和灯光，都由你设置。免费，开源。

**[下载 macOS、Windows 和 Linux 版](https://github.com/yzhang2907/lackey/releases/latest)**

🌐 [English](README.md) &nbsp; [日本語](README.ja.md)

</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/keymap-light.png">
  <img src="docs/screenshots/keymap-dark.png" alt="键位页：左边是设备图片，右边是每个按键的动作" width="100%">
</picture>

## 它能做什么

<img src="docs/screenshots/halo.png" alt="光环：一个圆形菜单，中间的旋钮会转向选中的选项" width="300" align="right">

### 用旋钮打开菜单

按下旋钮，屏幕上会出现光环，也就是一个圆形菜单。转动旋钮选择，再按一下执行。

光环里的选项可以发送按键、打开应用、运行宏，或者打开另一个光环。

### 一个按键做好几件事

单击、双击和长按可以分别做不同的事。换一个层，又是一整套新的动作。

用"按住锁定"，按一下就一直按住某个键，再按一下才松开。用按键说话时很方便。

<br clear="right">

### 想让哪盏灯亮都可以

每一层的每盏灯都能单独设置，也可以直接选一个预设。灯还可以平时不亮，等你按下按键或转动旋钮时才亮。

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/lights-light.png">
  <img src="docs/screenshots/lights-dark.png" alt="灯光页：每盏灯的模式，下面是一排预设" width="100%">
</picture>

### 还有这些

- 发送按键、鼠标点击、滚动和指针移动。
- 切换应用，运行宏。
- 设置降噪、休眠时间和自动关机时间。
- 显示电量。

## 安装

| 系统 | 怎么做 |
|---|---|
| Linux | 看[在 Linux 上安装](docs/install-linux.zh.md)。里面有 Debian、Ubuntu、Arch、CachyOS 和 Fedora 的步骤 |
| macOS | 看[在 macOS 上安装](docs/install-macos.zh.md) |
| Windows | 从[最新版本](https://github.com/yzhang2907/lackey/releases/latest)下载 `.msi` 或 `-setup.exe` 文件，然后运行 |

### 各系统能用哪些功能

Lackey 还在早期阶段，有些功能和系统有关：

| 功能 | Linux | macOS | Windows |
|---|---|---|---|
| 按键和旋钮 | 可用 | 可用 | 没有测试 |
| 鼠标输出 | 可用 | 没有测试 | 没有测试 |
| 光环 | 可用。在 Wayland 上，菜单的位置由桌面决定 | 没有测试 | 没有测试 |
| 切换应用 | 在 X11 上可用。在 Wayland 上，只能找到通过 XWayland 运行的应用 | 还不能用 | 还不能用 |

## 使用 Lackey

关闭窗口后，Lackey 会继续运行。要重新打开窗口，点击托盘或菜单栏里的 Lackey 图标。

要修改一个按键：

1. 打开"键位"页，选择一个按键。
2. 选择一个动作。
3. 点击"保存"。

如果想让顶部按键按住空格，再按一次才松开，先选择"顶部按键"，再选择"单击"。选择空格，然后选择"按住锁定"。

Lackey 运行时，你的设置才有效。一次只运行一个 Lackey。如果同时运行两个，每次按键都会算两次。

在 Linux 上，Lackey 把设置保存在 `~/.config/lackey/keymap.json`。`docs/examples` 里有示例文件。想试用的话，打开"设置"页，在"键位文件"的"替换键位"一行点击"导入文件…"。这会替换你现在的键位，想保留的话请先导出。

## 更新

Lackey 不会检查更新。请从[发布页](https://github.com/yzhang2907/lackey/releases/latest)下载新版本，直接覆盖安装。

## 命令行

<details>
<summary>在终端里使用设备</summary>

你也可以在终端里使用设备。下面的命令只从设备读取：

```sh
cargo run -p lackey-cli -- list      # 查找接收器
cargo run -p lackey-cli -- status    # 显示电量，以及设备是否开机
cargo run -p lackey-cli -- keys      # 显示设备里保存的键位
```

下面的命令不打开窗口，直接运行 Lackey。使用之前请先退出应用。

```sh
cargo run -p lackey-cli -- run --config docs/examples/knob-moves-pointer.json
```

要查看所有命令，运行 `cargo run -p lackey-cli -- --help`。使用 `set-key` 时要小心，它会修改设备里保存的键位。请记下它显示的旧值，这样以后可以改回来。

</details>

## 文档

| # | 文档 | 内容 |
|---|---|---|
| 01 | [架构](docs/01-architecture.zh.md) | 代码怎么组织，有哪些已知风险 |
| 02 | [协议笔记](docs/02-protocol-notes.zh.md) | 设备怎么和电脑通信 |
| 03 | [配置格式](docs/03-config-format.zh.md) | 键位文件里写什么 |
| 04 | [发版](docs/04-releasing.zh.md) | 怎么发布新版本 |

如果你想修改代码，请先看 [AGENTS.md](AGENTS.md) 里的项目规则。

## 致谢

Lackey 用到了下面这些项目的成果。它们都使用 MIT 许可证。许可证全文在 [LICENSE](LICENSE) 和 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

- [HaloKey](https://github.com/jiangzhuo/halokey) 的作者是 jiangzhuo，Lackey 就是从它开始的。大部分代码来自它。Lackey 是一个独立的项目，所以 Lackey 的问题请在这里报告，不要报告给 HaloKey。
- [olanzi](https://github.com/MrCroxx/olanzi) 的作者是 Croxx，它是同一设备的 macOS 应用。Lackey 对设备的了解大多来自它的笔记。Lackey 还用了它的一部分代码和测试，键位格式也由它的格式改来。
- [vibed](https://github.com/ihavespoons/vibed) 的作者是 Ben Gittins，它是一个 macOS 后台服务。它弄清了鼠标、电源、麦克风、待机和灯光命令的用法。
- [Open VibeKey](https://github.com/palaemonboy/OpenVibeKey) 的作者是 palaemonboy，它是一个 macOS 应用。设置窗口里的设备图片来自它。

Lackey 是社区项目。它不是 Ulanzi 或 Kehwin 做的，也没有得到它们的认可。Lackey 不包含也不加载它们的任何软件。

## 许可证

[MIT](LICENSE)
