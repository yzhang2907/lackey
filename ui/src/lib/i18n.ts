// UI strings. The English text is the source text and the lookup key: t("Hold"). ZH and JA hold the translations;
// this file is the only place in ui/src where Chinese or Japanese belongs.
// When two strings read the same in English but differ in Chinese or Japanese, add a context in parentheses to the
// key and give the displayed English in EN. Placeholders such as {n} are filled in by t(key, vars).
export const ZH = {
  "Keymap": "键位", "Settings": "设置", "Connected": "已连接", "Disconnected": "未连接", "Idle, control handed back": "空闲中，已交还控制",
  "Receiver present, key unit asleep": "接收器在，本体关机", "Battery": "电量", "Firmware": "固件", "Unsaved": "未保存",
  "Top key": "顶部按键", "Middle key": "中间按键", "Bottom key": "底部按键", "Knob press": "旋钮按下", "Turn right": "右旋", "Turn left": "左旋",
  "Press": "单击", "Double": "双击", "Long press": "长按", "Hold": "保持按住", "Toggle hold": "切换按住", "Tap once": "短按一次", "Burst": "连按", "×": "次",
  "Common": "常用", "Letters": "字母", "F keys": "功能键", "Keypad": "数字键盘", "Mouse": "鼠标", "Combo": "组合键", "APP": "APP", "Macro": "宏", "Halo": "光环", "Pointer": "指针",
  "Discard changes": "撤销更改", "Dismiss": "忽略", "Save locally": "保存到本机", "Saved": "已保存", "Transparent": "透明继承", "No action": "不执行动作", "Disable gesture": "关闭手势",
  "Layer backlight": "本层背光", "Edit…": "编辑…", "Edit": "编辑", "Follow Layer 0": "跟随 Layer 0",
  "Vibe Key": "Vibe Key", "Lighting": "灯光", "Microphone": "麦克风", "Power": "电源", "Halo wheel": "光环转盘", "Keymap file": "键位配置", "General": "通用",
  "Status": "状态", "Key unit online": "本体在线", "Key unit offline": "本体离线", "Hand back when idle": "空闲后交还控制", "Never": "永不", "min": "分钟",
  "Launch at login": "登录时启动", "Language": "界面语言", "Refresh": "刷新状态", "Light mode": "灯光模式", "Off (all lights)": "全灭", "All on": "全亮", "Work": "工作",
  "All-on brightness": "全亮亮度", "Sleep / auto power-off": "休眠 / 自动关机", "Standby delay": "待机延时", "Capture": "收音", "Noise reduction": "硬件降噪",
  "Per-light effects are set per layer on the Keymap page": "各灯效果在键位页按 Layer 设置", "Current file": "当前文件", "About": "关于",
  "Position": "出现位置", "Around the pointer": "指针周围", "Screen centre": "屏幕中央", "Auto close": "自动关闭", "s": "秒", "Size": "大小", "Small": "小", "Medium": "中", "Large": "大",
  "Pick a gesture above, then a keycode below": "点击上方的手势，再从下面选一个键码", "Pointer step": "指针步长", "px": "像素",
  "Not available in this build yet": "在本机构建里还没有的功能", "Complex action": "复杂动作", "None": "无",
  "Switch to": "切换到", "Library": "动作库", "heartbeats": "心跳", "echoes": "回显",
  "Wheel ↑": "滚轮↑", "Wheel ↓": "滚轮↓", "Left button": "左键", "Right button": "右键", "Middle button": "中键", "Mouse 4": "鼠标键 4", "Mouse 5": "鼠标键 5",
  "type ": "类型", "Invalid": "无效码", "Left Control": "左 Control", "Left Shift": "左 Shift", "Left Alt": "左 Alt", "Left Super": "左 Super",
  "Right Control": "右 Control", "Right Shift": "右 Shift", "Right Alt": "右 Alt", "Right Super": "右 Super",
  "Turn to choose · press to confirm · any key cancels": "拧旋钮选择 · 按下确认 · 按任意键取消",
  "Not set (lights untouched)": "未设置（不管灯）", "Brightness": "亮度", "Collapse": "收起", "Off (one light)": "关", "Solid": "常亮", "Breathe": "呼吸",
  "Leave lights alone (remove this layer's backlight)": "不管灯（删除本层背光）", "Key 1": "键 1", "Key 2": "键 2", "Key 3": "键 3", "Knob": "旋钮", "Active layer": "当前活动的层",
  "Active while held, back on release": "按住时切到该层，松开回来", "Press to turn on, press again to turn off": "按一下开、再按一下关",
  "Keeps only this layer; TO(0) returns to the base layer": "只留该层；TO(0) 回到基础层", "Only the next key press or knob turn uses this layer": "只有下一次按键或下一段旋钮转动走该层",
  "MO cannot go on a double press": "双击不能用 MO",
  "Scroll": "滚动", "Fast scroll": "快速滚动", "Notches per trigger": "每次滚动格数", "Edit halo": "编辑光环", "New halo": "新建光环", "Scroll down for more": "向下滚动查看更多", "No visible light on this device": "此设备无可见灯",
  "Halo name": "光环名称", "Back": "返回", "Name": "名称", "(empty)": "（空）", "Slot": "槽位", "Delete halo": "删除光环", "Cancel": "取消", "Save halo": "保存光环",
  "Cannot delete, referenced by": "被以下位置引用，无法删除",
  "Click here, then press the combo": "点这里，然后按下组合键", "Recording: modifiers first, then the main key; Esc clears": "录制：先按修饰键再按主键；Esc 清空", "That key is not supported": "不支持这个键", "Main key…": "主键…", "Assign combo": "分配组合键",
  "Edit app": "编辑 APP", "Add app": "添加 APP", "Display name": "显示名称", "Executable path": "可执行文件路径", "Pick from open windows": "从当前打开的窗口选", "No windows found": "没有找到窗口", "Name is required": "名称不能为空", "Name must be 80 characters or fewer": "名称不能超过 80 字", "Fill in WM_CLASS or the path": "WM_CLASS 和路径至少填一个", "At most 16 apps": "应用最多 16 个", "Delete": "删除", "Save": "保存", "Done": "完成",
  "Device key table": "设备自身键位", "Write to device": "写入设备", "Read from device": "从设备读取", "Connection help": "连接帮助", "Linux needs a udev rule": "Linux 需要 udev 规则", " (the .deb installs it; see packaging/linux for manual setup)": "（.deb 会自动安装；手装见 packaging/linux）", "Replug the receiver after installing the rule": "装好规则后重新插拔接收器", "Press any key to wake the unit from standby; holding the power key turns it off": "本体待机后按任意键唤醒；电源键长按会关机", "Work: follows the Keymap page's layer backlight; Off / All on ignore it": "工作：按键位页的 Layer 背光；全灭 / 全亮时忽略分层背光", "Device did not accept it": "设备未接受", "System default input": "系统默认输入", "Set as default input": "设为系统默认输入", "Set as the system default input": "已设为系统默认输入", "h": "小时", "On window close": "关闭窗口时", "Stay in tray": "留在托盘", "Quit": "退出", "Import…": "导入…", "Export…": "导出…", "Load default keymap": "载入默认键位", "Build from device keys": "从设备键位生成", "Save or discard the Keymap page's changes first": "先保存或撤销键位页的改动", "Keymap file replaced": "已替换键位文件", "Exported to": "已导出到", "Appearance": "外观", "System": "跟随系统", "Dark": "深色", "Light": "浅色", "On": "已开启", "Off (switch)": "已关闭", "Window": "窗口", "New macro": "新建宏", "Nothing here yet": "还没有条目",
  "Edit macro": "编辑宏", "Macro name": "宏名称", "Steps": "步骤", "Remove last step": "清空最后一步", "Add steps on the right; new steps go after the selected one": "右边添加步骤；新步骤插在选中步骤之后", "While recording, keys the device injects into this focused window are captured too": "录制时 Lackey 窗口有焦点，设备注入的按键也会被录进来", "Add as step": "添加为步骤", "Wait": "等待", "Add wait": "添加等待", "At most 16 macros": "宏最多 16 个", "Delete macro": "删除宏", "Save macro": "保存宏", "A halo option cannot use the library, a layer switch or this halo itself": "光环选项不能引用功能库、切层或自己", "(unnamed)": "（未命名）",
  "Updates": "更新", "Lackey does not look for updates yet": "Lackey 目前不会检查更新", "Current version": "当前版本", "Check for updates automatically": "自动检查更新", "Check for updates": "检查更新", "Checking…": "正在检查…", "You're up to date": "已是最新版本", "New version available": "有新版本", "Release notes": "发布说明", "Download and install": "下载并安装", "Downloading": "正在下载", "Installing…": "正在安装…", "Running from source; updates are not automatic": "从源码运行，不自动更新", "Automatic updates are not supported for this install type": "这种安装方式不支持自动更新",
  "Layer": "Layer", "Switch to {name}": "切换到 {name}", "Macro ({n} steps)": "宏（{n} 步）", "Macro “{name}”": "宏「{name}」", "Halo “{name}”": "光环「{name}」", "Wait {n} s": "等待 {n} 秒",
  "Control {n}": "控件 {n}", "Halo “{name}” slot {n}": "光环「{name}」槽位 {n}", "At least one option is required": "至少要有一个选项", "Slot {n} has an action but no name": "槽位 {n} 有动作但没有名字", "The name of slot {n} must be 80 characters or fewer": "槽位 {n} 的名字不能超过 80 字", "At least one step is required": "至少要有一步", "At most 32 steps": "最多 32 步", "Step {n}: the wait must be 0.05–10 s": "第 {n} 步等待时间应为 0.05–10 秒", "Step {n} has no keys": "第 {n} 步没有按键",
};

/** An i18n key. Labels passed to t() through a variable are typed with it, so a missing entry is a compile error. */
export type Key = keyof typeof ZH;

/** Displayed English for the keys that carry a context; every other key is its own English text. */
export const EN: Partial<Record<Key, string>> = {
  "Off (all lights)": "Off", "Off (one light)": "Off", "Off (switch)": "Off",
};

// Device parts use the same words as the Japanese Vibe Key page: キー / ノブ / ハロー.
export const JA: Record<Key, string> = {
  "Keymap": "キーマップ", "Settings": "設定", "Connected": "接続中", "Disconnected": "未接続", "Idle, control handed back": "アイドル中、制御を返却済み",
  "Receiver present, key unit asleep": "レシーバーは接続、本体は電源オフ", "Battery": "バッテリー", "Firmware": "ファームウェア", "Unsaved": "未保存",
  "Top key": "上キー", "Middle key": "中キー", "Bottom key": "下キー", "Knob press": "ノブ押下", "Turn right": "右回し", "Turn left": "左回し",
  "Press": "押す", "Double": "ダブル", "Long press": "長押し", "Hold": "押し続け", "Toggle hold": "押して切替", "Tap once": "1 回だけ", "Burst": "連打", "×": "回",
  "Common": "よく使う", "Letters": "文字", "F keys": "F キー", "Keypad": "テンキー", "Mouse": "マウス", "Combo": "同時押し", "APP": "アプリ", "Macro": "マクロ", "Halo": "ハロー", "Pointer": "ポインタ",
  "Discard changes": "変更を破棄", "Dismiss": "閉じる", "Save locally": "この PC に保存", "Saved": "保存しました", "Transparent": "透過（下層を継承）", "No action": "何もしない", "Disable gesture": "ジェスチャを無効化",
  "Layer backlight": "レイヤーのバックライト", "Edit…": "編集…", "Edit": "編集", "Follow Layer 0": "Layer 0 に従う",
  "Vibe Key": "Vibe Key", "Lighting": "ライト", "Microphone": "マイク", "Power": "電源", "Halo wheel": "ハローダイヤル", "Keymap file": "キーマップファイル", "General": "一般",
  "Status": "状態", "Key unit online": "本体オンライン", "Key unit offline": "本体オフライン", "Hand back when idle": "アイドル時に制御を返す", "Never": "しない", "min": "分",
  "Launch at login": "ログイン時に起動", "Language": "表示言語", "Refresh": "更新", "Light mode": "ライトモード", "Off (all lights)": "全消灯", "All on": "全点灯", "Work": "動作時",
  "All-on brightness": "全点灯の明るさ", "Sleep / auto power-off": "スリープ / 自動オフ", "Standby delay": "スタンバイまで", "Capture": "集音", "Noise reduction": "HW ノイズ低減",
  "Per-light effects are set per layer on the Keymap page": "各ライトの効果はキーマップページでレイヤーごとに設定します", "Current file": "現在のファイル", "About": "情報",
  "Position": "表示位置", "Around the pointer": "ポインタの周り", "Screen centre": "画面中央", "Auto close": "自動で閉じる", "s": "秒", "Size": "サイズ", "Small": "小", "Medium": "中", "Large": "大",
  "Pick a gesture above, then a keycode below": "上でジェスチャを選び、下からキーコードを選びます", "Pointer step": "ポインタの移動量", "px": "px",
  "Not available in this build yet": "このビルドではまだ使えません", "Complex action": "複合アクション", "None": "なし",
  "Switch to": "に切替", "Library": "ライブラリ", "heartbeats": "ハートビート", "echoes": "エコー",
  "Wheel ↑": "ホイール↑", "Wheel ↓": "ホイール↓", "Left button": "左ボタン", "Right button": "右ボタン", "Middle button": "中ボタン", "Mouse 4": "マウス 4", "Mouse 5": "マウス 5",
  "type ": "タイプ ", "Invalid": "無効コード", "Left Control": "左 Ctrl", "Left Shift": "左 Shift", "Left Alt": "左 Alt", "Left Super": "左 Super",
  "Right Control": "右 Ctrl", "Right Shift": "右 Shift", "Right Alt": "右 Alt", "Right Super": "右 Super",
  "Turn to choose · press to confirm · any key cancels": "ノブを回して選択 · 押して決定 · 任意のキーで取消",
  "Not set (lights untouched)": "未設定（ライトはそのまま）", "Brightness": "明るさ", "Collapse": "閉じる", "Off (one light)": "消灯", "Solid": "点灯", "Breathe": "ブリージング",
  "Leave lights alone (remove this layer's backlight)": "ライトはそのまま（このレイヤーのバックライトを削除）", "Key 1": "キー 1", "Key 2": "キー 2", "Key 3": "キー 3", "Knob": "ノブ", "Active layer": "有効なレイヤー",
  "Active while held, back on release": "押している間だけ有効、離すと戻る", "Press to turn on, press again to turn off": "押すとオン、もう一度押すとオフ",
  "Keeps only this layer; TO(0) returns to the base layer": "このレイヤーだけを残す。TO(0) で基本レイヤーに戻る", "Only the next key press or knob turn uses this layer": "次のキー操作かノブの一続きの回転だけがこのレイヤーを使う",
  "MO cannot go on a double press": "MO はダブルには割り当てられません",
  "Scroll": "スクロール", "Fast scroll": "高速スクロール", "Notches per trigger": "1 回あたりの段数", "Edit halo": "ハローを編集", "New halo": "新しいハロー", "Scroll down for more": "下にスクロールしてさらに表示", "No visible light on this device": "このデバイスには見えるライトがありません",
  "Halo name": "ハロー名", "Back": "戻る", "Name": "名前", "(empty)": "（空）", "Slot": "スロット", "Delete halo": "ハローを削除", "Cancel": "キャンセル", "Save halo": "ハローを保存",
  "Cannot delete, referenced by": "次の場所で参照されているため削除できません",
  "Click here, then press the combo": "ここをクリックしてキーを同時押し", "Recording: modifiers first, then the main key; Esc clears": "記録：修飾キー → メインキーの順、Esc でクリア", "That key is not supported": "このキーは対応していません", "Main key…": "メインキー…", "Assign combo": "同時押しを割り当て",
  "Edit app": "アプリを編集", "Add app": "アプリを追加", "Display name": "表示名", "Executable path": "実行ファイルのパス", "Pick from open windows": "開いているウィンドウから選ぶ", "No windows found": "ウィンドウが見つかりません", "Name is required": "名前は必須です", "Name must be 80 characters or fewer": "名前は 80 文字以内にしてください", "Fill in WM_CLASS or the path": "WM_CLASS かパスのどちらかを入力してください", "At most 16 apps": "アプリは最大 16 個です", "Delete": "削除", "Save": "保存", "Done": "完了",
  "Device key table": "デバイス側のキー表", "Write to device": "デバイスに書き込む", "Read from device": "デバイスから読む", "Connection help": "接続のヘルプ", "Linux needs a udev rule": "Linux では udev ルールが必要です", " (the .deb installs it; see packaging/linux for manual setup)": "（.deb が自動で入れます。手動は packaging/linux 参照）", "Replug the receiver after installing the rule": "ルールを入れたらレシーバーを挿し直す", "Press any key to wake the unit from standby; holding the power key turns it off": "スタンバイ中は任意のキーで復帰。電源キー長押しは電源オフ", "Work: follows the Keymap page's layer backlight; Off / All on ignore it": "動作時：キーマップページのレイヤーバックライトに従う。全消灯 / 全点灯はそれを無視", "Device did not accept it": "デバイスが受け付けませんでした", "System default input": "システム既定の入力", "Set as default input": "既定の入力にする", "Set as the system default input": "システム既定の入力にしました", "h": "時間", "On window close": "ウィンドウを閉じたとき", "Stay in tray": "トレイに残す", "Quit": "終了", "Import…": "インポート…", "Export…": "エクスポート…", "Load default keymap": "既定のキーマップを読み込む", "Build from device keys": "デバイスのキー表から作る", "Save or discard the Keymap page's changes first": "先にキーマップページの変更を保存するか破棄してください", "Keymap file replaced": "キーマップファイルを置き換えました", "Exported to": "エクスポート先", "Appearance": "外観", "System": "システムに従う", "Dark": "ダーク", "Light": "ライト", "On": "オン", "Off (switch)": "オフ", "Window": "ウィンドウ", "New macro": "新しいマクロ", "Nothing here yet": "まだ項目がありません",
  "Edit macro": "マクロを編集", "Macro name": "マクロ名", "Steps": "ステップ", "Remove last step": "最後のステップを削除", "Add steps on the right; new steps go after the selected one": "右側でステップを追加。新しいステップは選択中の次に入ります", "While recording, keys the device injects into this focused window are captured too": "記録中は Lackey ウィンドウにフォーカスがあるため、デバイスが送るキーも記録されます", "Add as step": "ステップとして追加", "Wait": "待機", "Add wait": "待機を追加", "At most 16 macros": "マクロは最大 16 個です", "Delete macro": "マクロを削除", "Save macro": "マクロを保存", "A halo option cannot use the library, a layer switch or this halo itself": "ハローの項目にライブラリ・レイヤー切替・自分自身は使えません", "(unnamed)": "（名称未設定）",
  "Updates": "アップデート", "Lackey does not look for updates yet": "Lackey はまだアップデートを確認しません", "Current version": "現在のバージョン", "Check for updates automatically": "自動でアップデートを確認", "Check for updates": "アップデートを確認", "Checking…": "確認中…", "You're up to date": "最新バージョンです", "New version available": "新しいバージョンがあります", "Release notes": "リリースノート", "Download and install": "ダウンロードしてインストール", "Downloading": "ダウンロード中", "Installing…": "インストール中…", "Running from source; updates are not automatic": "ソースから実行中のため、自動更新は行われません", "Automatic updates are not supported for this install type": "このインストール方法では自動更新に対応していません",
  "Layer": "Layer", "Switch to {name}": "{name} に切替", "Macro ({n} steps)": "マクロ（{n} ステップ）", "Macro “{name}”": "マクロ「{name}」", "Halo “{name}”": "ハロー「{name}」", "Wait {n} s": "{n} 秒待つ",
  "Control {n}": "コントロール {n}", "Halo “{name}” slot {n}": "ハロー「{name}」スロット {n}", "At least one option is required": "選択肢が 1 つ以上必要です", "Slot {n} has an action but no name": "スロット {n} にアクションがありますが、名前がありません", "The name of slot {n} must be 80 characters or fewer": "スロット {n} の名前は 80 文字以内にしてください", "At least one step is required": "ステップが 1 つ以上必要です", "At most 32 steps": "ステップは最大 32 個です", "Step {n}: the wait must be 0.05–10 s": "ステップ {n}：待機時間は 0.05–10 秒にしてください", "Step {n} has no keys": "ステップ {n} にキーがありません",
};

export type Lang = "zh" | "en" | "ja";
export const LANGS: readonly Lang[] = ["en", "zh", "ja"];
/** Each language's own name, shown untranslated in the language menu. */
export const LANG_NAMES: Record<Lang, string> = { en: "English", zh: "简体中文", ja: "日本語" };
const TABLES: Record<Lang, Record<string, string>> = { en: EN, zh: ZH, ja: JA };

/** Use the saved preference if it is valid, otherwise English (the repository is public and English is its default). */
export function resolveLang(saved: string | null | undefined): Lang {
  return saved === "zh" || saved === "en" || saved === "ja" ? saved : "en";
}

let current: Lang = "en";
try { current = resolveLang(localStorage.getItem("lackey.lang")); } catch { /* jsdom or private mode */ }
export const lang = () => current;
/** Look up the English key in the current language; a missing entry falls back to English. `vars` fill `{name}` placeholders. */
export function t(key: string, vars?: Record<string, string | number>): string {
  const text = TABLES[current][key] ?? TABLES.en[key] ?? key;
  return vars ? text.replace(/\{(\w+)\}/g, (whole, name: string) => String(vars[name] ?? whole)) : text;
}
const pick = (v: Record<Lang, string>) => v[current];
/** Colon and separators follow the language: full-width in Chinese and Japanese, half-width plus a space in English. */
export const colon = () => pick({ zh: "：", en: ": ", ja: "：" });
export const listSep = () => pick({ zh: "、", en: ", ", ja: "、" });
export const sentenceSep = () => pick({ zh: "；", en: "; ", ja: "；" });
export function setLang(l: Lang) {
  current = l;
  try { localStorage.setItem("lackey.lang", l); } catch { /* ignore */ }
  if (typeof window !== "undefined") window.dispatchEvent(new Event("lackey-lang"));
}
