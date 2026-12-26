// UI strings. The English text is the source text and the lookup key: t("Hold"). ZH and JA hold the translations;
// this file is the only place in ui/src where Chinese or Japanese belongs.
// When two strings read the same in English but differ in Chinese or Japanese, add a context in parentheses to the
// key and give the displayed English in EN. Placeholders such as {n} are filled in by t(key, vars).
export const ZH = {
  "Keymap": "键位", "Settings": "设置", "Connected": "已连接", "Disconnected": "未连接",
  "Firmware": "固件", "Unsaved": "未保存",
  "Top key": "顶部按键", "Middle key": "中间按键", "Bottom key": "底部按键", "Knob press": "旋钮按下", "Turn right": "右旋", "Turn left": "左旋",
  "Press": "单击", "Double": "双击", "Long press": "长按", "Hold": "保持按住", "Toggle hold": "切换按住", "Tap once": "按一次", "Burst": "连按", "×": "次",
  "Common": "常用", "Letters": "字母", "F keys": "功能键", "Keypad": "数字键盘", "Mouse": "鼠标", "Combo": "组合键", "Macro": "宏", "Halo": "光环", "Pointer": "指针",
  "Discard changes": "放弃更改", "Dismiss": "关闭", "Save locally": "保存到本机", "Saved": "已保存", "Transparent": "透明",
  "Layer backlight": "本层背光", "Edit": "编辑", "Follow Layer 0": "跟随层 0",
  "Vibe Key": "Vibe Key", "Lighting": "灯光", "Microphone": "麦克风", "Power": "电源", "Halo wheel": "光环转盘", "Keymap file": "键位文件", "General": "通用",
  "Never": "永不", "min": "分钟",
  "Launch at login": "登录时启动", "Language": "语言", "Refresh": "刷新", "Light mode": "灯光模式", "Off (all lights)": "全灭", "All on": "全亮", "Work": "工作",
  "All-on brightness": "全亮亮度", "Standby delay": "待机时间", "Noise reduction": "降噪",
  "Current file": "当前文件",
  "Position": "位置", "Around the pointer": "指针周围", "Screen centre": "屏幕中央", "Auto close": "自动关闭", "s": "秒", "Size": "大小", "Small": "小", "Medium": "中", "Large": "大",
  "Pointer step": "指针步长", "px": "像素",
  "Complex action": "复杂动作", "None": "无",
  "Library": "动作库",
  "Wheel ↑": "滚轮↑", "Wheel ↓": "滚轮↓", "Left button": "左键", "Right button": "右键", "Middle button": "中键", "Mouse 4": "鼠标键 4", "Mouse 5": "鼠标键 5",
  "type ": "类型 ", "Invalid": "无效", "Left Control": "左 Control", "Left Shift": "左 Shift", "Left Alt": "左 Alt", "Left Super": "左 Super",
  "Right Control": "右 Control", "Right Shift": "右 Shift", "Right Alt": "右 Alt", "Right Super": "右 Super",
  "Brightness": "亮度", "Collapse": "收起", "Off (one light)": "关", "Solid": "常亮", "Breathe": "呼吸",
  "Knob": "旋钮", "Active layer": "当前活动的层",
  "Active while held, back on release": "按住时使用该层，松开后恢复", "Press to turn on, press again to turn off": "按一下开、再按一下关",
  "Keeps only this layer; TO(0) returns to the base layer": "只保留该层；TO(0) 回到基础层", "Only the next key press or knob turn uses this layer": "只有下一次按键或转动旋钮使用该层",
  "MO cannot go on a double press": "双击不能用 MO",
  "Scroll": "滚动", "Fast scroll": "快速滚动", "Notches per trigger": "每次滚动格数", "Edit halo": "编辑光环", "New halo": "新建光环",
  "Halo name": "光环名称", "Back": "返回", "Name": "名称", "(empty)": "（空）", "Slot": "槽位", "Delete halo": "删除光环", "Cancel": "取消",
  "Cannot delete, referenced by": "被以下位置引用，无法删除",
  "Click here, then press the combo": "点这里，然后按下组合键", "That key is not supported": "不支持这个键", "Main key…": "主键…", "Assign combo": "分配组合键",
  "Edit app": "编辑应用", "Add app": "添加应用", "Executable path": "可执行文件路径", "Pick from open windows": "从打开的窗口中选择", "No windows found": "没有找到窗口", "Name is required": "名称不能为空", "Name must be 80 characters or fewer": "名称不能超过 80 字", "Fill in WM_CLASS or the path": "WM_CLASS 和路径至少填一个", "At most 16 apps": "应用最多 16 个", "Delete": "删除", "Done": "完成",
  "Device key table": "设备自身键位", "Write to device": "写入设备", "Read from device": "从设备读取", "Connection help": "连接帮助", "Linux needs a udev rule": "Linux 需要 udev 规则", " (the .deb installs it; see packaging/linux for manual setup)": "（.deb 会自动安装；手动安装见 packaging/linux）", "Replug the receiver after installing the rule": "装好规则后重新插拔接收器", "Press any key to wake the unit from standby; holding the power key turns it off": "本体待机时按任意键唤醒；长按电源键会关机", "Set as default input": "设为默认输入", "Set as the system default input": "已设为系统默认输入", "h": "小时", "On window close": "关闭窗口时", "Stay in tray": "留在托盘", "Quit": "退出", "Import…": "导入…", "Export…": "导出…", "Load default keymap": "载入默认键位", "Build from device keys": "从设备键位生成", "Save or discard the Keymap page's changes first": "先保存或放弃键位页的更改", "Keymap file replaced": "已替换键位文件", "Exported to {path}": "已导出到 {path}", "Appearance": "外观", "System": "跟随系统", "Dark": "深色", "Light": "浅色", "New macro": "新建宏", "Nothing here yet": "这里还没有内容",
  "Edit macro": "编辑宏", "Macro name": "宏名称", "Steps": "步骤", "Add as step": "添加为步骤", "Wait": "等待", "Add wait": "添加等待", "At most 16 macros": "宏最多 16 个", "Delete macro": "删除宏", "A halo option cannot use the library, a layer switch or this halo itself": "光环选项不能使用动作库、切换层或这个光环本身", "(unnamed)": "（未命名）",
  "Updates": "更新", "Lackey does not look for updates yet": "Lackey 目前不会检查更新", "Current version": "当前版本", "Check for updates automatically": "自动检查更新", "Check for updates": "检查更新", "Checking…": "正在检查…", "You're up to date": "已是最新版本", "New version available": "有新版本", "Release notes": "发布说明", "Download and install": "下载并安装", "Downloading": "正在下载", "Installing…": "正在安装…", "Running from source; updates are not automatic": "从源码运行，不自动更新", "Automatic updates are not supported for this install type": "这种安装方式不支持自动更新",
  "Layer": "层", "Switch to {name}": "切换到 {name}", "Macro ({n} steps)": "宏（{n} 步）", "Macro “{name}”": "宏「{name}」", "Halo “{name}”": "光环「{name}」", "Wait {n} s": "等待 {n} 秒",
  "Control {n}": "控件 {n}", "Halo “{name}” slot {n}": "光环「{name}」槽位 {n}", "At least one option is required": "至少要有一个选项", "Slot {n} has an action but no name": "槽位 {n} 有动作但没有名称", "The name of slot {n} must be 80 characters or fewer": "槽位 {n} 的名称不能超过 80 字", "At least one step is required": "至少要有一步", "At most 32 steps": "最多 32 步", "Step {n}: the wait must be 0.05–10 s": "第 {n} 步等待时间应为 0.05–10 秒", "Step {n} has no keys": "第 {n} 步没有按键",
  "Idle, using the device's own keys": "空闲中，使用设备自身键位",
  "Key unit asleep or off": "本体待机或关机",
  "Clear": "清除",
  "Not set": "未设置",
  "Lackey leaves the lights as they are": "Lackey 不改动灯光",
  "Remove backlight": "删除背光",
  "Press Esc to clear": "按 Esc 清除",
  "Turn to choose, press to confirm, any key cancels": "转动旋钮选择，按下确认，按任意键取消",
  "App": "应用",
  "Move up": "上移",
  "Move down": "下移",
  "Add steps on the right": "在右边添加步骤",
  "Keys pressed on the device are recorded too": "设备上按下的键也会被录进来",
  "Key unit": "本体",
  "Receiver": "接收器",
  "Idle timeout": "空闲时间",
  "After this long without input, the device uses its own keys": "超过这段时间没有操作，设备改用自身键位",
  "Uses the layer backlight set on the Keymap page": "使用在键位页设置的各层背光",
  "Default input": "默认输入",
  "Auto power-off": "自动关机",
};

/** An i18n key. Labels passed to t() through a variable are typed with it, so a missing entry is a compile error. */
export type Key = keyof typeof ZH;

/** Displayed English for the keys that carry a context; every other key is its own English text. */
export const EN: Partial<Record<Key, string>> = {
  "Off (all lights)": "Off", "Off (one light)": "Off",
};

// Device parts use the same words as the Japanese Vibe Key page: キー / ノブ / ハロー.
export const JA: Record<Key, string> = {
  "Keymap": "キーマップ", "Settings": "設定", "Connected": "接続済み", "Disconnected": "未接続",
  "Firmware": "ファームウェア", "Unsaved": "未保存",
  "Top key": "上キー", "Middle key": "中キー", "Bottom key": "下キー", "Knob press": "ノブ押下", "Turn right": "右回し", "Turn left": "左回し",
  "Press": "押す", "Double": "ダブル", "Long press": "長押し", "Hold": "押し続ける", "Toggle hold": "押して切替", "Tap once": "1 回だけ", "Burst": "連打", "×": "回",
  "Common": "よく使う", "Letters": "文字", "F keys": "F キー", "Keypad": "テンキー", "Mouse": "マウス", "Combo": "同時押し", "Macro": "マクロ", "Halo": "ハロー", "Pointer": "ポインター",
  "Discard changes": "変更を破棄", "Dismiss": "閉じる", "Save locally": "この PC に保存", "Saved": "保存しました", "Transparent": "透過",
  "Layer backlight": "レイヤーのバックライト", "Edit": "編集", "Follow Layer 0": "レイヤー 0 に従う",
  "Vibe Key": "Vibe Key", "Lighting": "ライト", "Microphone": "マイク", "Power": "電源", "Halo wheel": "ハロー", "Keymap file": "キーマップファイル", "General": "一般",
  "Never": "なし", "min": "分",
  "Launch at login": "ログイン時に起動", "Language": "表示言語", "Refresh": "再読み込み", "Light mode": "点灯モード", "Off (all lights)": "全消灯", "All on": "全点灯", "Work": "動作時",
  "All-on brightness": "全点灯の明るさ", "Standby delay": "スタンバイまで", "Noise reduction": "ノイズ低減",
  "Current file": "現在のファイル",
  "Position": "表示位置", "Around the pointer": "ポインターの周り", "Screen centre": "画面中央", "Auto close": "自動で閉じる", "s": "秒", "Size": "サイズ", "Small": "小", "Medium": "中", "Large": "大",
  "Pointer step": "ポインターの移動量", "px": "px",
  "Complex action": "複合動作", "None": "なし",
  "Library": "ライブラリ",
  "Wheel ↑": "ホイール↑", "Wheel ↓": "ホイール↓", "Left button": "左ボタン", "Right button": "右ボタン", "Middle button": "中ボタン", "Mouse 4": "マウス 4", "Mouse 5": "マウス 5",
  "type ": "タイプ ", "Invalid": "無効", "Left Control": "左 Ctrl", "Left Shift": "左 Shift", "Left Alt": "左 Alt", "Left Super": "左 Super",
  "Right Control": "右 Ctrl", "Right Shift": "右 Shift", "Right Alt": "右 Alt", "Right Super": "右 Super",
  "Brightness": "明るさ", "Collapse": "閉じる", "Off (one light)": "消灯", "Solid": "点灯", "Breathe": "ブリージング",
  "Knob": "ノブ", "Active layer": "有効なレイヤー",
  "Active while held, back on release": "押している間だけ有効、離すと戻る", "Press to turn on, press again to turn off": "押すとオン、もう一度押すとオフ",
  "Keeps only this layer; TO(0) returns to the base layer": "このレイヤーだけを残す。TO(0) でベースレイヤーに戻る", "Only the next key press or knob turn uses this layer": "次にキーを押すかノブを回すときだけ、このレイヤーを使う",
  "MO cannot go on a double press": "MO はダブルには割り当てられません",
  "Scroll": "スクロール", "Fast scroll": "高速スクロール", "Notches per trigger": "1 回あたりの段数", "Edit halo": "ハローを編集", "New halo": "新しいハロー",
  "Halo name": "ハロー名", "Back": "戻る", "Name": "名前", "(empty)": "（空）", "Slot": "スロット", "Delete halo": "ハローを削除", "Cancel": "キャンセル",
  "Cannot delete, referenced by": "次の場所で参照されているため削除できません",
  "Click here, then press the combo": "ここをクリックしてキーを同時押し", "That key is not supported": "このキーは対応していません", "Main key…": "メインキー…", "Assign combo": "同時押しを割り当て",
  "Edit app": "アプリを編集", "Add app": "アプリを追加", "Executable path": "実行ファイルのパス", "Pick from open windows": "開いているウィンドウから選ぶ", "No windows found": "ウィンドウが見つかりません", "Name is required": "名前は必須です", "Name must be 80 characters or fewer": "名前は 80 文字以内にしてください", "Fill in WM_CLASS or the path": "WM_CLASS かパスのどちらかを入力してください", "At most 16 apps": "アプリは最大 16 個です", "Delete": "削除", "Done": "完了",
  "Device key table": "デバイスのキー", "Write to device": "デバイスに書き込む", "Read from device": "デバイスから読み取る", "Connection help": "接続のヘルプ", "Linux needs a udev rule": "Linux では udev ルールが必要です", " (the .deb installs it; see packaging/linux for manual setup)": "（.deb なら自動で入ります。手動の手順は packaging/linux を見てください）", "Replug the receiver after installing the rule": "ルールを入れたら、レシーバーを挿し直してください", "Press any key to wake the unit from standby; holding the power key turns it off": "スタンバイ中は、どれかのキーを押すと復帰します。電源キーを長押しすると電源が切れます", "Set as default input": "既定の入力にする", "Set as the system default input": "システム既定の入力にしました", "h": "時間", "On window close": "閉じるボタンの動作", "Stay in tray": "トレイに残す", "Quit": "終了", "Import…": "インポート…", "Export…": "エクスポート…", "Load default keymap": "既定のキーマップを読み込む", "Build from device keys": "デバイスのキーから作成", "Save or discard the Keymap page's changes first": "先にキーマップ画面の変更を保存するか破棄してください", "Keymap file replaced": "キーマップファイルを置き換えました", "Exported to {path}": "{path} にエクスポートしました", "Appearance": "外観", "System": "システムに従う", "Dark": "ダーク", "Light": "ライト", "New macro": "新しいマクロ", "Nothing here yet": "まだ項目がありません",
  "Edit macro": "マクロを編集", "Macro name": "マクロ名", "Steps": "ステップ", "Add as step": "ステップとして追加", "Wait": "待機", "Add wait": "待機を追加", "At most 16 macros": "マクロは最大 16 個です", "Delete macro": "マクロを削除", "A halo option cannot use the library, a layer switch or this halo itself": "ハローの選択肢には、ライブラリ、レイヤー切替、このハロー自身は使えません", "(unnamed)": "（名称未設定）",
  "Updates": "アップデート", "Lackey does not look for updates yet": "Lackey はまだアップデートを確認しません", "Current version": "現在のバージョン", "Check for updates automatically": "自動でアップデートを確認", "Check for updates": "アップデートを確認", "Checking…": "確認中…", "You're up to date": "最新バージョンです", "New version available": "新しいバージョンがあります", "Release notes": "リリースノート", "Download and install": "ダウンロードしてインストール", "Downloading": "ダウンロード中", "Installing…": "インストール中…", "Running from source; updates are not automatic": "ソースから実行中のため、自動アップデートは行われません", "Automatic updates are not supported for this install type": "このインストール方法では自動アップデートに対応していません",
  "Layer": "レイヤー", "Switch to {name}": "{name} に切替", "Macro ({n} steps)": "マクロ（{n} ステップ）", "Macro “{name}”": "マクロ「{name}」", "Halo “{name}”": "ハロー「{name}」", "Wait {n} s": "{n} 秒待つ",
  "Control {n}": "コントロール {n}", "Halo “{name}” slot {n}": "ハロー「{name}」のスロット {n}", "At least one option is required": "選択肢が 1 つ以上必要です", "Slot {n} has an action but no name": "スロット {n} には動作がありますが、名前がありません", "The name of slot {n} must be 80 characters or fewer": "スロット {n} の名前は 80 文字以内にしてください", "At least one step is required": "ステップが 1 つ以上必要です", "At most 32 steps": "ステップは最大 32 個です", "Step {n}: the wait must be 0.05–10 s": "ステップ {n}：待機時間は 0.05–10 秒にしてください", "Step {n} has no keys": "ステップ {n} にキーがありません",
  "Idle, using the device's own keys": "アイドル中、デバイスのキーを使用",
  "Key unit asleep or off": "本体はスリープ中か電源オフ",
  "Clear": "クリア",
  "Not set": "未設定",
  "Lackey leaves the lights as they are": "Lackey はライトを変更しません",
  "Remove backlight": "バックライトを削除",
  "Press Esc to clear": "Esc でクリア",
  "Turn to choose, press to confirm, any key cancels": "回して選択、押して決定、キーでキャンセル",
  "App": "アプリ",
  "Move up": "上へ移動",
  "Move down": "下へ移動",
  "Add steps on the right": "右側でステップを追加",
  "Keys pressed on the device are recorded too": "デバイスで押したキーも記録されます",
  "Key unit": "本体",
  "Receiver": "レシーバー",
  "Idle timeout": "アイドル時間",
  "After this long without input, the device uses its own keys": "この時間操作がないと、デバイスのキーを使います",
  "Uses the layer backlight set on the Keymap page": "キーマップ画面で設定したレイヤーのバックライトを使います",
  "Default input": "既定の入力",
  "Auto power-off": "自動電源オフ",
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
/** The page's lang attribute decides whether Han characters are drawn with Chinese or Japanese glyphs. */
const HTML_LANG: Record<Lang, string> = { en: "en", zh: "zh-CN", ja: "ja" };
function use(l: Lang) {
  current = l;
  if (typeof document !== "undefined") document.documentElement.lang = HTML_LANG[l];
}
/** Read the saved language again. The halo window needs this: it stays open while the main window changes the language. */
export function reloadLang() {
  try { use(resolveLang(localStorage.getItem("lackey.lang"))); } catch { /* private mode: keep the current language */ }
}
reloadLang();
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
export const sentenceSep = () => pick({ zh: "；", en: "; ", ja: "。" });
export function setLang(l: Lang) {
  use(l);
  try { localStorage.setItem("lackey.lang", l); } catch { /* ignore */ }
  if (typeof window !== "undefined") window.dispatchEvent(new Event("lackey-lang"));
}
