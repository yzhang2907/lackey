# 03 · 配置格式
> 🌐 [English](03-config-format.md)

> 📚 文档集：[README](../README.zh.md) · [01 架构](01-architecture.zh.md) · [02 协议笔记](02-protocol-notes.zh.md) · **03 配置格式** · [04 发版](04-releasing.zh.md)

Lackey 只保存一个 JSON 文件，Linux 上在 `~/.config/lackey/keymap.json`。设置窗口编辑它；`lackey run --config` 和 `lackey export-keymap` 用同一种结构。结构源自 olanzi 的 `HostKeymap`，但文件是 Lackey 自己的：版本固定为 6，不接受 olanzi 的文件。

大小：内容最多 32 KiB，按紧凑 JSON 计算（缩进等空白不计）；文件超过 1 MiB 直接拒绝，不做解析。设置窗口写出的是带缩进的格式，替换文件前会先确认要写的字节能读回来。启动时读不了这个文件，Lackey 改用设备里存的键位，并在设置窗口里显示错误；文件保持原样，下次保存时先把它复制成 `keymap.json.unreadable-<Unix 秒数>`（Linux 和 macOS 上只有你自己能读）。

---

## 1. 顶层

```json
{
  "version": 6,
  "controls": [ … 六项，index 0–5 … ],
  "layers": [ { "id": 1, "controls": [ … ] } ],
  "actionLibrary": [ { "id": "UUID", "name": "…", "slot": 0, "action": { … } } ],
  "halos": [ { "id": "main", "name": "Main menu", "options": [ … ] } ],
  "doublePressWindow": 0.25,
  "longPressThreshold": 0.5
}
```

| 字段 | 含义 |
|---|---|
| `version` | 固定 `6`。其他值一律拒绝（Lackey 没发布过，没有需要继续读的旧格式）。 |
| `controls` | 恰好六项，每个控件一项：0 键 1、1 键 2、2 键 3、3 旋钮按下、4 右拧、5 左拧。 |
| `layers` | 可选的稀疏覆盖层 1–3，由 §3 的切层动作（`momentaryLayer`、`toggleLayer`、`toLayer`、`oneShotLayer`）激活。 |
| `actionLibrary` | 可选的可复用应用或宏动作，由 `library` 动作引用。 |
| `halos` | 可选的环形菜单，见 §4。 |
| `lighting` | 可选的分层背光：`{ "lights": [ { "mode": "off|solid|breathe|press|toggleHold|turn", "brightness": 0–20 } ×4 ] }`，顺序为键 1、键 2、键 3、旋钮。`layers[]` 里的每一层也可以带。`press` 和 `toggleHold` 让灯平时熄灭，只在该控件被按下期间，或它的按住锁定生效期间，以 `brightness` 常亮。`turn` 则在旋钮转动期间常亮，到最后一格之后 300 毫秒为止，光环打开时也一样；灯光页只为旋钮提供它。变化在 100 毫秒后才写入，所以更短的按下不会显示。运行时把编号最高的活动层的记录（没有则用顶层的）写进设备四盏指示灯，亮着的灯的 `work_time` 写成 255（工作模式下灯效显示 `work_time` 秒，255 即常显），`breathe_level` 与全局亮度保持不动。分层背光只在设备全局灯光模式为"工作"时写入；"全灭"和"全亮"是总开关，运行时不会覆盖。灯光页的"灯光"开关在"工作"和"全灭"之间切换。AU05 的键 1 没有可见的灯，所以只有键 2、键 3 和旋钮会显示，运行时总是把键 1 的灯设为关。固件 4.4.2 上亮度 2 与 20 肉眼差别明显（2026-10-18 实测）。每次按层写入都会给亮着的灯重发 `kind` 与 `work_time`，因为固件只让这次写到的灯（重新）开始显示，没写到的会被打断。几盏呼吸灯会一起开始，但之后会逐渐错开，运行时不纠正（见 [02](02-protocol-notes.zh.md) §6）。全部缺省 = 从不碰灯。需要版本 6。 |
| `doublePressWindow` | 0.15–0.5 秒。 |
| `longPressThreshold` | 0.3–2 秒，必须大于双击窗口。 |

## 2. 一个控件

```json
{
  "index": 3,
  "press": [ { "type": 2, "code": 42 } ],
  "pressAction": { "halo": { "_0": "main" } },
  "doublePress": [ { "type": 2, "code": 40 } ],
  "longPress": null,
  "pressBehavior": "hold",
  "pressTapCount": 2,
  "doublePressBehavior": "tap",
  "doublePressTapCount": 2,
  "longPressBehavior": "hold",
  "longPressTapCount": 2,
  "inheritedGestures": []
}
```

- `press` 是单击的键盘条目列表；有 `pressAction` 时以它为准。`doublePress` / `longPress` 也是同样一对；缺失这一对表示关闭该手势。
- 旋钮转动（index 4、5）只有单击动作，输出方式只能是 `hold`。
- 输出方式：`hold` 跟随物理按住，`tap` 发一次脉冲，`burst` 发 `…TapCount` 次脉冲（2–20）。双击不能是 `hold`。
- `toggle`（按住锁定）：手势触发后开始按住条目列表里的键盘键和鼠标按键，同一控件下一次按下时松开。控件松开时什么都不做；结束按住的那一下也不触发别的动作，不管当前在哪层。index 0–3 的单击、双击、长按都能用；旋钮转动（index 4、5）会被拒绝。条目里没有能按住的键（无动作或只有滚轮）时等同 `tap`；`keyboard` 以外的动作照常执行一次。
- 按住的键盘键会像普通键盘一样重复，`hold` 和 `toggle` 都一样；延迟和速度用系统设置。Lackey 在 Windows 上目前还不发送重复。
- 按住锁定没有超时。它在该控件下一次按下时结束；保存键位、退出应用、拔掉接收器或本体离线时也会结束。按住期间不会空闲交还。光环打开时先由它接收按键与旋钮按下（见 §4），关掉光环的那一下不会结束按住，需要再按一次。
- `inheritedGestures` 只在 `layers` 里有效；列出的手势透传到更低的层。

## 3. 条目与动作

键盘条目是 `{ "type": 2, "code": <HID usage> }`；修饰键是 `0xE0`–`0xE7`；键码 `0` 表示不执行动作。鼠标页条目是 `{ "type": 7, "code": n }`，`0`–`4` 为鼠标按键 1–5，`5` / `6` 为滚轮上 / 下，每次触发一格（要更多格用 `scroll` 动作）。

动作沿用 olanzi 的标签形式 `{ "<kind>": { "_0": <value> } }`：

| 类型 | 值 | 说明 |
|---|---|---|
| `keyboard` | 条目列表 | 与普通条目列表相同。 |
| `application` | `{ "bundleIdentifier", "path", "name" }` | Linux X11：`bundleIdentifier` 匹配 `WM_CLASS`，也作为 `gtk-launch` 的桌面文件 id；`path` 是可执行文件。macOS：bundle id / `.app` 路径 / 名称。Windows：可执行文件名 / 路径。 |
| `macro` | 步骤列表 | 步骤为 `keyboard`、`application` 或 `delay`（`{ "delay": { "_0": 0.3 } }`，0.05–10 秒），1–32 步。 |
| `library` | UUID 字符串 | 引用 `actionLibrary`。 |
| `momentaryLayer` | 1–3 | QMK 的 `MO`。控件按住期间生效。只限按键与旋钮按下的单击或长按。 |
| `toggleLayer` | 1–3 | Lackey 扩展，QMK 的 `TG`。该层没开就打开，开着就关掉；松开后保持。按键与旋钮按下的任何手势。 |
| `toLayer` | 0–3 | Lackey 扩展，QMK 的 `TO`。只留这一层锁定（`0` = 回到 Layer 0），并丢掉还没用的一次性层；`momentaryLayer` 按住的层保留到那个键松开。按键与旋钮按下的任何手势。 |
| `oneShotLayer` | 1–3 | Lackey 扩展，QMK 的 `OSL`。下一次按键或旋钮按下走该层，之后回落。如果先转旋钮，整段连续转动都走该层，最后一格之后 1 秒或下一次按下时回落。按键与旋钮按下的任何手势。 |
| `pointerMove` | `{ "dx", "dy" }` | Lackey 扩展。每次触发的像素位移，各不超过 ±1000，不能同时为零。 |
| `scroll` | `{ "dx", "dy" }` | Lackey 扩展。每次触发滚动的格数，方向同屏幕坐标（`dy` 正值向下，`dx` 正值向右），各不超过 ±10，不能同时为零。旋钮每格作为一个事件一次发出，转得快也不会像 `burst` 那样排队；一格滚多远仍由系统和各应用决定。 |
| `halo` | 光环 id | Lackey 扩展。打开该菜单。 |

活动层是三者的并集：`momentaryLayer` 按住的层、`toggleLayer` / `toLayer` 锁定的层、还没用掉的一次性层；几层都定义了同一手势时，编号高的层优先。锁定层在空闲交还和重连后保留，保存新键位时清空；一次性层在空闲、断线和保存时丢弃。AU05 没有屏幕，给每个锁定层配自己的 `lighting` 才看得出当前在哪层；Layer 0 也要有记录，否则切回 Layer 0 后灯会停在上一层的效果。

设置窗口通过应用编辑器与宏编辑器维护 `actionLibrary`（应用编辑器可借 `list_windows` 从当前 X11 窗口里挑 WM_CLASS / 可执行文件），组合键从真实键盘录制（修饰键 `0xE0`–`0xE7` 在前、主键在后）。宏步骤内联复制应用，不引用动作库。

## 4. 光环

```json
{
  "id": "main",
  "name": "Main menu",
  "options": [
    { "label": "Chrome", "action": { "application": { "_0": { "bundleIdentifier": "google-chrome", "path": "", "name": "Chrome" } } } },
    { "label": "More…", "action": { "halo": { "_0": "more" } } }
  ]
}
```

一到八个选项；文字与 id 为 1–80 字；选项动作可以是除 `library` 和切层动作（`momentaryLayer`、`toggleLayer`、`toLayer`、`oneShotLayer`）之外的任何动作。光环打开时，旋钮旋转选择、旋钮按下确认、任意按键取消、空闲几秒自动关闭（默认 4 秒，设置窗口可改）。

设置窗口里的光环编辑器只写有动作的选项，顺序即选项顺序。屏幕上转盘的出现位置、超时与大小放在 `settings.json`（`halo` 段），不在键位文件里。

## 5. 示例

- [`examples/knob-moves-pointer.json`](examples/knob-moves-pointer.json)：旋钮移动指针。
- [`examples/switch-apps-and-macro.json`](examples/switch-apps-and-macro.json)：按键切换应用，旋钮按下跑宏。
- [`examples/halo-menu.json`](examples/halo-menu.json)：旋钮按下上的两级光环。
- [`examples/layer-backlight.json`](examples/layer-backlight.json)：按住键 1 让三个键呼吸（分层背光）。
- [`examples/knob-modes.json`](examples/knob-modes.json)：旋钮按下用 `toLayer` 让旋钮在滚动、方向键、撤销 / 重做之间轮换（旋钮灯显示当前模式）；键 1 是 `oneShotLayer`，接下来的那段旋钮转动切换浏览器标签页。

## 6. settings.json

应用偏好和键位文件放在一起的 `settings.json` 里，不进键位文件：

| 键 | 值 | 默认 |
|---|---|---|
| `idleMinutes` | 多少分钟没操作后把设备交还给它自己的固件；`0` = 永不 | `5` |
| `halo.position` | `pointer` 或 `center` | `pointer` |
| `halo.timeoutSeconds` | 光环几秒后自动关闭 | `4` |
| `halo.size` | `small`、`medium`、`large` | `medium` |
| `showWindowOnStart` | 启动 Lackey 时打开设置窗口（`true`）还是只显示托盘或菜单栏图标（`false`） | `true` |
| `closeToTray` | 关闭设置窗口时留在托盘（`true`）还是退出（`false`） | `true` |

界面语言与外观是本机偏好，不进这个文件。
