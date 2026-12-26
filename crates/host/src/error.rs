use core::fmt;

use lackey_i18n::tr;
use lackey_proto::Control;

/// Config validation errors that the UI can show directly; the text follows the current language
/// (the Chinese matches olanzi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnsupportedVersion,
    InvalidControls,
    InvalidLayer,
    InvalidLayerAction,
    /// A layer held on a press shares its control with a double press.
    HeldLayerWithDouble {
        control: u8,
        layer: u8,
    },
    InvalidTiming,
    InvalidLongPressTapCount,
    InvalidPressTapCount,
    /// Backlight brightness out of range.
    InvalidLighting,
    /// The backlight record does not have four lights.
    InvalidLightingCount,
    InvalidDoublePressBehavior,
    /// Toggle hold is set on a knob turn.
    ToggleOnRotation,
    InvalidInheritedGestures,
    UnsupportedGesture,
    InvalidName,
    TooLarge,
    InvalidApplication,
    InvalidStepCount,
    InvalidDelay,
    InvalidLibraryName,
    InvalidLibrarySlot,
    InvalidLibraryAction,
    DuplicateLibraryEntry,
    MissingLibraryAction,
    UnsupportedKeyEntry(u8, u8),
    TooManyKeyEntries,
    InvalidPointerDelta,
    InvalidScrollDelta,
    NotQueueable,
    InvalidHalo,
    MissingHalo,
    Json(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::UnsupportedVersion => tr!(
                "这个键位文件来自其他版本的 Lackey，无法使用。",
                "This keymap file was made for a different version of Lackey.",
                "このキーマップファイルは、別のバージョンの Lackey 用です。"
            ),
            Error::InvalidControls => tr!(
                "键位里必须有全部 6 个控件，每个只能出现一次。",
                "The keymap must have each of the six controls exactly once.",
                "キーマップには、6 つのコントロールを 1 回ずつ含める必要があります。"
            ),
            Error::InvalidLayer => tr!(
                "层的编号只能是 1–3，不能重复；每层里控件的编号只能是 0–5，也不能重复。",
                "Layers must be numbered 1 to 3 and controls 0 to 5. Each layer can appear only once, and each control only once in a layer.",
                "レイヤー番号は 1–3、各レイヤーのコントロール番号は 0–5 で、それぞれ重複しないようにしてください。"
            ),
            Error::InvalidLayerAction => tr!(
                "切换层的动作只能放在按键或「旋钮按下」上，不能放在转动旋钮上。「按住时用这一层」不能放在双击上。可以选第 1–3 层，「切换到这一层」还可以选第 0 层。",
                "Layer actions can only go on keys or the knob press, not on knob turns. \"While held, use layer\" cannot go on a double press. The layer must be 1 to 3, or 0 to 3 for \"Switch to layer\".",
                "レイヤーの動作を設定できるのは、キーとノブの押し込みだけです。ノブの回転には設定できません。「押している間だけ使うレイヤー」は「2 回押し」には設定できません。レイヤーは 1–3、「切り替え先のレイヤー」では 0–3 を指定してください。"
            ),
            Error::HeldLayerWithDouble { control, layer } => {
                let name = Control::name_of(*control);
                tr!(
                    "第 {layer} 层的{name}：单击设了「按住时用这一层」，就不能再设双击。请清除其中一个。",
                    "{name} on layer {layer}: \"While held, use layer\" on Press cannot be combined with a Double action. Clear one of them.",
                    "{name}（レイヤー {layer}）：「押す」に「押している間だけ使うレイヤー」を設定した場合、「2 回押し」に動作は設定できません。どちらかをクリアしてください。"
                )
            }
            Error::InvalidTiming => tr!(
                "双击间隔必须在 0.15–0.5 秒之间，长按时间必须在 0.3–2 秒之间，而且长按时间要比双击间隔长。",
                "The double press time must be 0.15 to 0.5 s and the long press time 0.3 to 2 s. The long press time must be the longer one.",
                "「2 回押し」の判定時間は 0.15–0.5 秒、「長押し」の判定時間は 0.3–2 秒とし、「長押し」のほうを長くしてください。"
            ),
            Error::InvalidInheritedGestures => tr!(
                "第 0 层不能用「同第 0 层」。",
                "Layer 0 cannot use \"Same as layer 0\".",
                "レイヤー 0 では「レイヤー 0 と同じ」を使えません。"
            ),
            Error::InvalidPressTapCount => tr!(
                "单击和双击的连按次数必须在 2–20 之间。",
                "A burst on press or double press must be 2 to 20 times.",
                "「押す」と「2 回押し」の連打回数は 2–20 回にしてください。"
            ),
            Error::InvalidLighting => tr!(
                "灯光亮度必须在 0–20 之间。",
                "Light brightness must be between 0 and 20.",
                "ライトの明るさは 0–20 の範囲にしてください。"
            ),
            Error::InvalidLightingCount => tr!(
                "每层的灯光设置必须包含全部 4 盏灯。",
                "The light settings of a layer must include all four lights.",
                "レイヤーのライトの設定は 4 つ分すべて必要です。"
            ),
            Error::InvalidDoublePressBehavior => tr!(
                "双击不能用「按住」，请改用「按一次」「连按」或「按住锁定」。",
                "A double press cannot be held. Choose Tap once, Burst or Toggle hold.",
                "「2 回押し」では「押している間」を使えません。「1 回だけ」「連打」「押して固定」のいずれかを選んでください。"
            ),
            Error::ToggleOnRotation => tr!(
                "转动旋钮不能用「按住锁定」，请改用「按一次」或「连按」。",
                "Knob turns cannot use Toggle hold. Choose Tap once or Burst.",
                "ノブの回転では「押して固定」を使えません。「1 回だけ」か「連打」を選んでください。"
            ),
            Error::InvalidLongPressTapCount => tr!(
                "长按的连按次数必须在 2–20 之间。",
                "A burst on long press must be 2 to 20 times.",
                "「長押し」の連打回数は 2–20 回にしてください。"
            ),
            Error::UnsupportedGesture => tr!(
                "转动旋钮不能设置双击或长按。",
                "Knob turns cannot have a double press or long press.",
                "ノブの回転には「2 回押し」や「長押し」を設定できません。"
            ),
            Error::InvalidName => tr!(
                "键位名称不能为空，且不能超过 80 个字符。",
                "The keymap needs a name of at most 80 characters.",
                "キーマップ名は 1–80 文字にしてください。"
            ),
            Error::TooLarge => tr!(
                "键位内容不能超过 32 KiB（空格和换行不算），文件不能超过 1 MiB。",
                "The keymap is too large. It can be at most 32 KiB without spaces and line breaks, and the file at most 1 MiB.",
                "キーマップの内容は 32 KiB 以内（空白を除く）、ファイルは 1 MiB 以内にしてください。"
            ),
            Error::InvalidApplication => tr!(
                "请选择有效的应用。",
                "Choose a valid app.",
                "有効なアプリを選んでください。"
            ),
            Error::InvalidStepCount => tr!(
                "一个宏必须有 1–32 步。",
                "A macro must have 1 to 32 steps.",
                "マクロのステップは 1–32 個にしてください。"
            ),
            Error::InvalidDelay => tr!(
                "宏的等待时间必须在 0.05–10 秒之间。",
                "A wait in a macro must be 0.05 to 10 s.",
                "マクロの待機時間は 0.05–10 秒にしてください。"
            ),
            Error::InvalidLibraryName => tr!(
                "应用和宏的名称不能为空，也不能超过 80 个字符。",
                "Every app and macro needs a name of at most 80 characters.",
                "アプリやマクロの名前は 1–80 文字にしてください。"
            ),
            Error::InvalidLibrarySlot => tr!(
                "宏和应用各最多 16 个，编号只能是 0–15。",
                "You can have at most 16 macros and 16 apps, each numbered 0 to 15.",
                "マクロとアプリは、それぞれ 16 個まで登録できます（番号 0–15）。"
            ),
            Error::InvalidLibraryAction => tr!(
                "应用和宏的列表里有别的内容，这里只能放应用和宏。",
                "The list of apps and macros contains something that is neither.",
                "アプリとマクロの一覧に、それ以外の項目が含まれています。"
            ),
            Error::DuplicateLibraryEntry => tr!(
                "每个应用和宏都要有有效的 ID 和自己的编号，不能重复。",
                "Every app and macro needs its own valid ID and its own number.",
                "アプリとマクロには、それぞれ有効な ID と番号が必要です。重複はできません。"
            ),
            Error::MissingLibraryAction => tr!(
                "这里用的应用或宏已经不存在了，请重新选择。",
                "The app or macro used here no longer exists. Choose another one.",
                "指定したアプリまたはマクロは、もう存在しません。選び直してください。"
            ),
            Error::UnsupportedKeyEntry(kind, code) => tr!(
                "不支持这个按键：类型 0x{kind:02X}，键码 0x{code:02X}。",
                "This key is not supported: type 0x{kind:02X}, code 0x{code:02X}.",
                "対応していないキーです（種類 0x{kind:02X}、キーコード 0x{code:02X}）。"
            ),
            Error::TooManyKeyEntries => tr!(
                "一个动作最多包含 24 个按键。",
                "An action can have at most 24 keys.",
                "1 つの動作に設定できるキーは 24 個までです。"
            ),
            Error::InvalidPointerDelta => tr!(
                "指针的移动距离不能为 0，每个方向最多 1000 像素。",
                "Pointer movement cannot be zero or more than 1000 px in any direction.",
                "ポインターの移動量は 0 以外で、各方向 1000 ピクセル以内にしてください。"
            ),
            Error::InvalidScrollDelta => tr!(
                "滚动格数不能为 0，每个方向最多 10 格。",
                "Scrolling cannot be zero or more than 10 notches in any direction.",
                "スクロール量は 0 以外で、各方向 10 段以内にしてください。"
            ),
            Error::NotQueueable => tr!(
                "这个动作不能在这里执行。",
                "This action cannot be used here.",
                "この動作はここでは使えません。"
            ),
            Error::InvalidHalo => tr!(
                "光环要有 ID、名称和 1–8 个带名称的选项，选项里不能用动作库或切换层。",
                "A halo needs its own ID, a name and 1 to 8 slots, each with a name. Slots cannot switch layers or use the library.",
                "ハローには、ID、名前、名前付きの項目 1–8 個が必要です。項目にライブラリやレイヤー切替は設定できません。"
            ),
            Error::MissingHalo => tr!(
                "要打开的光环不存在。",
                "The halo used here does not exist.",
                "指定したハローが存在しません。"
            ),
            Error::Json(message) => tr!(
                "这不是有效的键位文件：{message}",
                "This is not a valid keymap file: {message}",
                "正しいキーマップファイルではありません：{message}"
            ),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e.to_string())
    }
}
