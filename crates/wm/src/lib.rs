//! Platform backends for switching to / launching apps, implementing `halokey-host`'s [`Launcher`].
//!
//! Linux: X11 EWMH (`_NET_CLIENT_LIST` / `WM_CLASS` / `_NET_ACTIVE_WINDOW`); Wayland has no common
//! protocol and will be adapted per compositor later. The macOS (NSWorkspace + `open`) and Windows
//! (Win32) backends have only been checked by compiling.
//!
//! Meaning of the [`ApplicationTarget`] fields on Linux: `bundle_identifier` = class or instance of
//! WM_CLASS (case-insensitive), also used as the desktop file ID for `gtk-launch`; `path` = path to
//! the executable; `name` is for display only.

#![deny(unsafe_code)]

use halokey_host::{Activation, ApplicationTarget, Launcher};
use halokey_i18n::tr;
use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod x11;

/// A launcher whose launches all fail immediately and whose targets are never in the foreground,
/// for environments without a window management backend.
#[derive(Debug, Default)]
pub struct Unavailable {
    /// Reason, for logging.
    pub reason: String,
}

impl Launcher for Unavailable {
    fn launch(&mut self, _target: &ApplicationTarget) -> Activation {
        let a = Activation::pending();
        a.complete(false);
        a
    }
    fn is_frontmost(&mut self, _target: &ApplicationTarget) -> bool {
        false
    }
}

/// Open the default backend for the current platform; on failure return [`Unavailable`] with the
/// reason, rather than keeping the daemon from starting.
pub fn open_default() -> Box<dyn Launcher> {
    #[cfg(target_os = "linux")]
    {
        match x11::X11Launcher::connect() {
            Ok(l) => Box::new(l),
            Err(e) => Box::new(Unavailable {
                reason: e.to_string(),
            }),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Box::new(Unavailable {
            reason: tr!(
                "此平台的切换应用后端尚未实现",
                "Switching apps is not implemented on this platform yet",
                "このプラットフォームではアプリの切り替えがまだ実装されていません"
            ),
        })
    }
}

/// A top-level window currently open, for the APP editor to pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    /// Class of WM_CLASS (written to `bundleIdentifier` on Linux).
    pub class: String,
    /// Instance of WM_CLASS.
    pub instance: String,
    /// `_NET_WM_NAME`, falling back to `WM_NAME`; empty when unavailable.
    pub title: String,
    /// `/proc/<pid>/exe`; empty when unavailable.
    pub exe: String,
}

impl WindowInfo {
    /// Drop windows without a class, deduplicate by class (keeping the title seen first), and sort
    /// by class case-insensitively.
    pub fn dedup_sorted(items: Vec<WindowInfo>) -> Vec<WindowInfo> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<WindowInfo> = items
            .into_iter()
            .filter(|w| !w.class.is_empty())
            .filter(|w| seen.insert(w.class.to_ascii_lowercase()))
            .collect();
        out.sort_by_key(|w| w.class.to_ascii_lowercase());
        out
    }
}

/// Result of `list_windows`: the windows that can be listed, plus the reason why the list may be
/// incomplete / empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowList {
    pub windows: Vec<WindowInfo>,
    pub error: Option<String>,
}

/// In a Wayland session X11 only sees XWayland clients, and native Wayland apps are not in the
/// list; give the user a one-line reason.
#[cfg(target_os = "linux")]
fn session_note(wayland_display: Option<&str>, session_type: Option<&str>) -> Option<String> {
    let wayland = wayland_display.is_some_and(|d| !d.is_empty())
        || session_type.is_some_and(|t| t.eq_ignore_ascii_case("wayland"));
    wayland.then(|| {
        tr!(
            "Wayland 会话：只能列出 XWayland 窗口，原生 Wayland 应用请手填",
            "Wayland session: only XWayland windows can be listed; enter native Wayland apps by hand",
            "Wayland セッション：一覧に出せるのは XWayland のウィンドウだけです。ネイティブの Wayland アプリは手入力してください"
        )
    })
}

/// List the current top-level windows; when unavailable or possibly incomplete, include the reason
/// (Wayland, no X connection, not Linux).
pub fn list_windows() -> WindowList {
    #[cfg(target_os = "linux")]
    {
        let env = |k: &str| std::env::var(k).ok();
        let note = session_note(
            env("WAYLAND_DISPLAY").as_deref(),
            env("XDG_SESSION_TYPE").as_deref(),
        );
        match x11::list_windows() {
            Ok(windows) => WindowList {
                windows,
                error: note,
            },
            Err(e) => WindowList {
                windows: Vec::new(),
                error: Some(note.map_or_else(
                    || {
                        tr!(
                            "连接 X 服务器失败：{e}",
                            "Could not connect to the X server: {e}",
                            "X サーバーに接続できません：{e}"
                        )
                    },
                    |n| {
                        tr!(
                            "{n}（X 连接失败：{e}）",
                            "{n} (X connection failed: {e})",
                            "{n}（X への接続に失敗：{e}）"
                        )
                    },
                )),
            },
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        WindowList {
            windows: Vec::new(),
            error: Some(tr!(
                "此平台还没有窗口列表",
                "Window listing is not available on this platform yet",
                "このプラットフォームではまだウィンドウ一覧を取得できません"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_sorted_keeps_first_title_per_class_and_sorts() {
        let w = |class: &str, title: &str| WindowInfo {
            class: class.into(),
            instance: class.to_ascii_lowercase(),
            title: title.into(),
            exe: String::new(),
        };
        let out = WindowInfo::dedup_sorted(vec![
            w("Zed", "z1"),
            w("chrome", "c1"),
            w("Zed", "z2"),
            w("", "no class"),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(
            (out[0].class.as_str(), out[0].title.as_str()),
            ("chrome", "c1")
        );
        assert_eq!(
            (out[1].class.as_str(), out[1].title.as_str()),
            ("Zed", "z1")
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn wayland_sessions_get_a_reason_and_x11_sessions_none() {
        assert!(session_note(Some("wayland-0"), None).is_some());
        assert!(session_note(None, Some("wayland")).is_some());
        assert_eq!(session_note(None, Some("x11")), None);
        assert_eq!(session_note(None, None), None);
    }
}
