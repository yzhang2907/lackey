//! Logging to stderr and to a file in the system's log folder.

use tauri::Wry;
use tauri::plugin::TauriPlugin;
use tauri_plugin_log::{Builder, Target, TargetKind};

/// Size in bytes at which the log file starts over.
const MAX_FILE_SIZE: u128 = 1024 * 1024;

/// Default level. With `LACKEY_DEBUG` set (to anything), Lackey's own debug messages are logged
/// too: every key event, gesture transition, layer change and backlight write.
fn level_for_lackey(debug: bool) -> log::LevelFilter {
    if debug {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    }
}

/// The plugin that receives everything written with the `log` macros. The file is what is left to
/// look at when the app was not started from a terminal.
pub(crate) fn plugin() -> TauriPlugin<Wry> {
    let level = level_for_lackey(std::env::var_os("LACKEY_DEBUG").is_some());
    Builder::new()
        .clear_targets()
        .max_file_size(MAX_FILE_SIZE)
        .target(Target::new(TargetKind::Stderr))
        .target(Target::new(TargetKind::LogDir { file_name: None }))
        .level(log::LevelFilter::Warn)
        .level_for("lackey_app", level)
        .level_for("lackey_runtime", level)
        .build()
}
