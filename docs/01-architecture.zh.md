# 01 · 架构
> 🌐 [English](01-architecture.md)

> 📚 文档集：[README](../README.zh.md) · **01 架构** · [02 协议笔记](02-protocol-notes.zh.md) · [03 配置格式](03-config-format.zh.md) · [04 发版](04-releasing.zh.md)

Lackey 的设计笔记，描述的是现有代码；还没做的部分会注明是计划或尚未完成。**[CONFIRMED]** 表示该事实在真机上实测过。

---

## 1. 目标

1. 一套代码覆盖 Linux、macOS 和 Windows；平台相关代码只存在于适配 crate 里。
2. 不含厂商二进制文件：TEA 协议按公开的逆向记录自行实现。
3. 主机侧执行：Lackey 运行时设备只上报原始控件事件，由主机决定做什么。分层、手势、光环菜单和指针移动都是靠这一点实现的。
4. Lackey 不运行时，设备照样能当普通键盘用，按最后一次写入的六格表工作。

## 2. Crate 划分

```text
crates/i18n      后端用户可见文案的语言（zh / en / ja）。应用按界面语言设置它；
                 各 crate 用 `tr!("...")` 写这类文案，原文是英文。
crates/i18n-macros  `tr!` 宏，编译时从 `locales/` 查出译文。
crates/proto     TEA（32 轮、ECB、小端半字）、64 字节帧、命令表、
                 按键配置编解码、条目类型 0x02 / 0x03 / 0x07。无 I/O，无平台代码。
crates/hid       hidapi 传输。打开接口 3（usage page 0xFFFC），写 report ID 0x55
                 + 63 字节，读 64 字节回复，维持心跳，轮询热插拔。
crates/host      HostKeymap 模型（JSON 结构源自 olanzi，只认版本 6）、手势路由
                 （单击 / 双击 / 长按、旋钮格数）、四层、QMK 风格宏、
                 动作执行。纯逻辑、确定性，用假时钟做单元测试。
crates/input     trait Injector { key_down, key_up, mouse_button, wheel, pointer_move }
                 Linux：uinput · macOS：CGEvent · Windows：SendInput
crates/wm        trait Launcher { launch(app) -> Activation, is_frontmost(app), poll() }
                 Linux：目前用 X11 EWMH，Wayland 以后按合成器逐个适配 · macOS：NSWorkspace · Windows：Win32
crates/runtime   设备服务：由一个线程管理传输、心跳、路由、注入器和执行器；
                 接收命令，输出快照和事件。命令行工具与桌面应用共用。
crates/cli       命令行工具 `lackey`：读写设备、监听厂商通道，
                 也可以不开桌面应用直接运行键位配置（`lackey run`）。
apps/lackey     Tauri 2：托盘、设置窗口（webview）、光环悬浮窗
ui/              两个窗口共用的 Svelte 5 + Vite 前端（`index.html`、`halo.html` → `ui/dist`）
```

依赖方向严格自上而下：`apps` → `runtime` → `host` → `proto`；`crates/cli` 和桌面应用一样位于最上层。`runtime` 还负责组装 `hid`、`input` 和 `wm`，这三个 crate 互不依赖：`hid` 用到 `proto`，`wm` 用到 `host`，`input` 两者都用。以上 crate 都依赖 `i18n`，而 `i18n` 在工作区内只依赖 `i18n-macros`。

错误都用专门的类型表示：大多数 crate 都有自己的 `Error`，`runtime` 返回的 `Error` 包装了 `hid`、`proto` 和 `host` 的错误。应用的 `Error` 序列化后就是错误文字，所以前端收到的是普通字符串。日志统一用 `log` 宏输出。命令行工具把日志写到 stderr。应用除了写到 stderr，还会写进系统日志目录下的 `Lackey.log`（Linux 上文件名是 `lackey.log`）：macOS 上的目录是 `~/Library/Logs/dev.lackey.app`，Linux 上是 `~/.local/share/dev.lackey.app/logs`，Windows 上是 `%LOCALAPPDATA%\dev.lackey.app\logs`。设置 `LACKEY_DEBUG=1` 后，还会记录背光写入；在应用里，还会记录按键事件、手势状态变化和层切换。

## 3. 数据流

```text
device ──vendor event──▶ hid ──▶ host (gesture router, layers) ──▶ action
                                                                   ├─▶ input (keys, mouse)
                                                                   ├─▶ wm (switch app)
                                                                   ├─▶ halo overlay (show / rotate / pick)
                                                                   └─▶ shell command
```

心跳让设备保持在厂商事件模式。Lackey 停止时，或设备空闲达到设定时间后，会交还控制权，由固件重新按设备里保存的键位表直接发送按键。因空闲交还后，只要设备再有操作，Lackey 就会重新接管。电脑进入睡眠时，Lackey 不做特别处理。如果本体掉线而接收器还插着，Lackey 会松开所有按住的键；它每 10 秒向接收器查询一次本体是否在线，有键按住时改为每 2 秒查询一次。如果查询失败，即使有键按住，也要等 10 秒再查下一次。

## 4. 光环悬浮层

- 第二个 Tauri 窗口：透明、无边框、置顶、不进任务栏、**不可聚焦**。它绝不能抢焦点，因为选中的动作要注入到开始转动旋钮时的那个活动应用。
- 转动旋钮切换选项，按下旋钮确认，超时或按任一按键取消。
- 每个光环有一到八个选项；除切层动作和动作库引用外，每个选项可以是任意主机动作，所以一个光环也能打开另一个光环。
- 平台说明：Linux X11 上直接可用。**Wayland 于 2026-10-20 在嵌套的 GNOME Shell（mutter 46）会话里实测**：设置窗口和光环悬浮窗都能用（按下旋钮时没有看到明显问题）；GTK 在 Wayland 下既不能置顶窗口，也不能指定窗口位置，所以悬浮窗出现在合成器安排的位置。窗口列表与应用切换仍走 XWayland（只认 X11 客户端）。macOS 上需要使用不会激活应用的面板；Windows 上需要使用不会激活窗口的窗口样式。

## 5. 沿用的协议事实

| 事实 | 来源 |
|---|---|
| **[CONFIRMED]** TEA 密钥、delta `0x9E3779B9`、32 轮，`TEA_Enc(00×8) == 38 90 c4 99 a3 60 aa ad` | olanzi 文档 02 |
| **[CONFIRMED]** 明文 64 字节，整体加密，但 report ID 之后只发密文的前 63 字节；回复只解密前 56 字节 | olanzi 文档 02 |
| **[CONFIRMED]** 按键表读 `01 06 50 01 <index>`，写 `01 06 50 04 <index> 01 <num> <type> <code>`，确认 `81 06 50 14` | olanzi 文档 02 §6 |
| **[CONFIRMED]** 条目类型 `0x07` 是鼠标页：键码 N = 按键 N+1，`0x05` / `0x06` = 滚轮上 / 下，没有指针移动 | olanzi 文档 05 §10，2026-10-16 在 Linux 上实测 |
| **[CONFIRMED]** Linux 把接口 3 暴露为 `/dev/hidraw`；不发心跳也能读 | olanzi 文档 05 §10 |

## 6. 已知风险

| 风险 | 对策 |
|---|---|
| Windows HID 要求输出报告长度与描述符完全一致 | 连同 report ID 补齐到 64 字节，发布前在真机上验证 |
| macOS：`IOHIDManagerOpen` 要么全部打开，要么全部失败 | hidapi 用 `IOHIDDeviceOpen` 逐个打开设备；需要验证，绝不能退回 manager 调用 |
| Wayland 不支持窗口置顶 | 有 layer-shell 的环境用 layer-shell，其他环境在文档里写明降级行为 |
| 在 NVIDIA 显卡上，WebKitGTK 用 DMA-BUF 渲染器时窗口一片空白 | 应用启动时自动设置 `WEBKIT_DISABLE_DMABUF_RENDERER=1`，已经设置过的则不改 |
| `/dev/hidraw` 和 `/dev/uinput` 默认只有 root 可用 | 附带 udev 规则，让当前登录用户可以访问（`uaccess`） |
| 主机崩溃后，设备停留在厂商事件模式，按键没有反应 | 心跳看门狗，并根据社区报告在文档里记录固件的超时恢复行为 |

## 7. 里程碑

1. `proto` 及其单元测试（依据证据日志编写）；`hid` 在三个平台上读出六格表。**Linux 已于 2026-10-16 完成**；macOS 与 Windows 还要在真机上运行验证。
2. 无界面守护进程：心跳、厂商事件、键盘和鼠标注入、JSON 键位文件（Lackey 自己的格式，不接受 olanzi 的文件）。**Linux 上的 `lackey run` 已于 2026-10-16 在真机上验证**（键 1 打出 `f`，键 2 发出 Enter，旋钮滚动页面，换上 `docs/examples/knob-moves-pointer.json` 后，旋钮移动了指针）。切换应用与宏已于 2026-10-16 在 GNOME/X11 上用 `docs/examples/switch-apps-and-macro.json` 验证：按键把 Text Editor 与 Chrome 切到前台，按下旋钮切到编辑器并打出 `hi`。**里程碑 2 在 Linux 上完成。**
3. 托盘和设置窗口。**Linux 已于 2026-10-16 完成**（`apps/lackey`，Tauri 2.12，原生 HTML/JS，JSON 编辑器加表单式动作与光环编辑器、设备面板、开机自启动开关、写入设备备用）。**前端已于 2026-10-17 重做**（重设计第 1 期）：`ui/` 改为 Svelte 5 + Vite + TypeScript，olanzi 风格的键位页（层切换栏、产品渲染图、手势卡片、分类键码面板、由 Rust 端校验的保存 / 撤销）和只读的设置页；分层背光、光环编辑器和其余设置的写入留到后续各期。
4. 光环悬浮层。**Linux 已于 2026-10-16 完成**：不可聚焦的透明窗口由运行时事件驱动；转动旋钮选择，按下旋钮确认，按键取消，空闲 4 秒后关闭；嵌套光环已验证。**转盘重做和光环编辑器：2026-10-18**（第 3 期）：Surface Dial 式扇形转盘，可设大小 / 位置 / 超时；整页光环编辑器。**组合键录制、应用编辑器和宏编辑器：2026-10-18**（第 4 期）。**日文界面，默认英文：2026-10-18**（第 5 期）。
5. 灯光、麦克风、电源设置；打包、签名、自动更新。**灯光读写与设备信息已于 2026-10-16 完成**；`cargo tauri build` 可以生成带 udev 规则的 `.deb`。麦克风与待机写入已完成。**自动更新的代码已于 2026-10-24 写好，但目前关闭**：在 Lackey 有自己的更新签名密钥之前，它不会检查更新（见 [04 发版](04-releasing.zh.md)）。开启后，deb、macOS .app、Windows NSIS / MSI 安装版会检查更新并提醒，用户确认后再安装（从源码运行的不会更新）。CI 会创建草稿 release，维护者检查后再发布。macOS 版只有 ad-hoc 签名，所以每次更新后用户都要重新授予辅助功能权限。尚未完成：开启自动更新、用固定证书签名 macOS 版、Developer ID 公证与 Windows 代码签名。
