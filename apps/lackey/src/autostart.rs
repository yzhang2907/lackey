//! Launch at login: XDG autostart on Linux, a LaunchAgent on macOS.

use std::path::{Path, PathBuf};

use lackey_i18n::tr;

/// Location of the launch-at-login entry: XDG autostart on Linux, a per-user LaunchAgent on macOS.
/// On macOS, a missing HOME is an error rather than falling back to the current directory (which
/// would write the plist to `./Library/LaunchAgents`).
fn autostart_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        let home = home.ok_or_else(|| {
            tr!(
                "没有 HOME 环境变量，找不到 ~/Library/LaunchAgents",
                "HOME is not set, so ~/Library/LaunchAgents cannot be found",
                "HOME 環境変数がないため ~/Library/LaunchAgents が見つかりません"
            )
        })?;
        return Ok(home
            .join("Library/LaunchAgents")
            .join(format!("{LAUNCH_AGENT_LABEL}.plist")));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(base.join("autostart").join("lackey.desktop"))
}

/// Label of the LaunchAgent, identical to the bundle identifier.
const LAUNCH_AGENT_LABEL: &str = "dev.lackey.app";

/// XDG autostart entry with Exec pointing to `exe`.
fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=lackey\nComment=Ulanzi Vibe Key control center\nExec={}\nIcon=lackey-app\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

/// macOS LaunchAgent: start `exe` once at login; KeepAlive is not set, so it is not relaunched
/// after the user quits.
fn launch_agent_plist(exe: &Path) -> String {
    let exe = exe
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
\t<key>Label</key>\n\
\t<string>{LAUNCH_AGENT_LABEL}</string>\n\
\t<key>ProgramArguments</key>\n\
\t<array>\n\
\t\t<string>{exe}</string>\n\
\t</array>\n\
\t<key>RunAtLoad</key>\n\
\t<true/>\n\
\t<key>ProcessType</key>\n\
\t<string>Interactive</string>\n\
</dict>\n\
</plist>\n"
    )
}

/// macOS applies App Translocation to downloaded apps that have not been moved: they run from a
/// random read-only path, which changes on the next launch.
fn is_translocated(exe: &Path) -> bool {
    exe.components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new("AppTranslocation"))
}

#[tauri::command]
pub(crate) fn get_autostart() -> bool {
    autostart_path().is_ok_and(|p| p.exists())
}

/// Launch at login: write / delete the login entry (XDG autostart on Linux, LaunchAgent on macOS),
/// pointing to the current executable.
#[tauri::command]
pub(crate) fn set_autostart(enabled: bool) -> Result<bool, String> {
    let path = autostart_path()?;
    if !enabled {
        match std::fs::remove_file(&path) {
            Ok(()) => return Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.to_string()),
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let entry = if cfg!(target_os = "macos") {
        if is_translocated(&exe) {
            return Err(tr!("Lackey 正从临时位置运行（App Translocation），这个路径下次登录就失效了。请先把 Lackey 拖进「应用程序」文件夹，再从那里打开它，然后开启「登录时启动」", "Lackey is running from a temporary location (App Translocation), which will not exist at next login. Drag Lackey into the Applications folder, open it from there, then turn on Launch at login", "Lackey が一時的な場所から実行されています（App Translocation）。この場所は次回ログイン時には使えません。Lackey を「アプリケーション」フォルダにドラッグし、そこから開いてからログイン時の起動をオンにしてください"));
        }
        launch_agent_plist(&exe)
    } else {
        desktop_entry(&exe)
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, entry).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn launch_agent_runs_the_exe_once_at_login() {
        let plist = super::launch_agent_plist(std::path::Path::new(
            "/Applications/lackey.app/Contents/MacOS/lackey-app",
        ));
        assert!(plist.contains("<string>dev.lackey.app</string>"));
        assert!(
            plist.contains("<string>/Applications/lackey.app/Contents/MacOS/lackey-app</string>")
        );
        assert!(plist.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(!plist.contains("KeepAlive"));
    }

    #[test]
    fn launch_agent_escapes_xml_in_the_path() {
        let plist =
            super::launch_agent_plist(std::path::Path::new("/Users/a&b/<x>.app/lackey-app"));
        assert!(plist.contains("<string>/Users/a&amp;b/&lt;x&gt;.app/lackey-app</string>"));
    }

    #[test]
    fn translocated_paths_are_detected() {
        assert!(super::is_translocated(std::path::Path::new(
            "/private/var/folders/xy/abc/T/AppTranslocation/1234-ABCD/d/lackey.app/Contents/MacOS/lackey-app"
        )));
        assert!(!super::is_translocated(std::path::Path::new(
            "/Applications/lackey.app/Contents/MacOS/lackey-app"
        )));
    }

    #[test]
    fn desktop_entry_points_at_the_exe() {
        let entry = super::desktop_entry(std::path::Path::new("/usr/bin/lackey-app"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=/usr/bin/lackey-app\n"));
    }
}
