//! Tray menu and system notification text in three languages (matching the UI languages `en` / `zh`
//! / `ja`). The text here is in the language given by the caller; other backend messages such as
//! errors follow the global language through `halokey_i18n::tr!`.

pub use halokey_i18n::Lang;

/// Unknown values are always treated as English (same as the UI's `resolveLang`).
pub fn resolve_lang(s: &str) -> Lang {
    halokey_i18n::resolve(s)
}

pub struct TrayText {
    pub open: &'static str,
    pub quit: &'static str,
}

pub fn tray_text(lang: Lang) -> TrayText {
    match lang {
        Lang::En => TrayText {
            open: "Open settings",
            quit: "Quit",
        },
        Lang::Zh => TrayText {
            open: "打开设置",
            quit: "退出",
        },
        Lang::Ja => TrayText {
            open: "設定を開く",
            quit: "終了",
        },
    }
}

pub fn install_update_label(lang: Lang, version: &str) -> String {
    match lang {
        Lang::En => format!("Install update v{version}…"),
        Lang::Zh => format!("安装更新 v{version}…"),
        Lang::Ja => format!("アップデート v{version} をインストール…"),
    }
}

/// System notification for a new version: (title, body).
pub fn update_notification(lang: Lang, version: &str) -> (String, String) {
    match lang {
        Lang::En => (
            format!("HaloKey v{version} is available"),
            "Open Settings to install it.".into(),
        ),
        Lang::Zh => (
            format!("HaloKey v{version} 可以更新了"),
            "打开设置即可安装。".into(),
        ),
        Lang::Ja => (
            format!("HaloKey v{version} が利用可能です"),
            "設定を開いてインストールしてください。".into(),
        ),
    }
}

/// The user cancelled the system authorization while installing an update: the settings page's
/// error line shows this sentence instead of the plugin's English error.
pub fn install_cancelled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Authorization cancelled; you can try again later",
        Lang::Zh => "已取消授权，可以稍后再试",
        Lang::Ja => "認証がキャンセルされました。あとでもう一度お試しください",
    }
}

/// Install was clicked but there is no longer an update to install (for example, another operation
/// just changed the state).
pub fn nothing_to_install(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No update to install",
        Lang::Zh => "没有可安装的更新",
        Lang::Ja => "インストールできるアップデートはありません",
    }
}

/// The version number is invalid when opening the release notes (only digits, letters, `.`, `-` and
/// `+` are allowed).
pub fn invalid_version(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Invalid version number",
        Lang::Zh => "版本号无效",
        Lang::Ja => "バージョン番号が正しくありません",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_language_falls_back_to_english() {
        assert!(matches!(resolve_lang("fr"), Lang::En));
        assert!(matches!(resolve_lang("ja"), Lang::Ja));
        assert_eq!(tray_text(Lang::Zh).open, "打开设置");
        assert_eq!(tray_text(Lang::En).quit, "Quit");
        assert_eq!(tray_text(Lang::Ja).open, "設定を開く");
        assert_eq!(
            install_update_label(Lang::En, "0.2.0"),
            "Install update v0.2.0…"
        );
        assert!(update_notification(Lang::Zh, "0.2.0").0.contains("v0.2.0"));
    }

    #[test]
    fn install_errors_are_localized() {
        assert_eq!(nothing_to_install(Lang::En), "No update to install");
        assert_eq!(nothing_to_install(Lang::Zh), "没有可安装的更新");
        assert_eq!(invalid_version(Lang::En), "Invalid version number");
        assert_eq!(invalid_version(Lang::Zh), "版本号无效");
        assert!(!nothing_to_install(Lang::Ja).is_empty() && !invalid_version(Lang::Ja).is_empty());
    }
}
