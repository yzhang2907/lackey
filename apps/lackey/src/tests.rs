//! Tests of `tauri.conf.json`.

fn tauri_conf() -> serde_json::Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
}

#[test]
fn config_does_not_create_a_second_tray_icon() {
    // A trayIcon in the config would make Tauri create another tray icon without a menu; the
    // tray is only created in setup.
    assert!(tauri_conf()["app"].get("trayIcon").is_none());
}

#[test]
fn linux_window_icon_is_not_upscaled_from_32px() {
    // On Linux the default window icon is the first PNG in bundle.icon, which the Dock and
    // Alt+Tab display enlarged.
    let conf = tauri_conf();
    let first_png = conf["bundle"]["icon"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .find(|p| p.ends_with(".png"))
        .unwrap();
    let png =
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(first_png)).unwrap();
    // The PNG IHDR directly follows the 8-byte signature: length 4 + type 4, with the width in
    // bytes 16..20 (big-endian).
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    assert!(width >= 128, "{first_png} is only {width}px");
}

#[test]
fn updater_never_points_at_another_project() {
    let conf = tauri_conf();
    assert_eq!(
        conf["bundle"]["createUpdaterArtifacts"],
        super::update::UPDATES_ENABLED
    );
    let up = &conf["plugins"]["updater"];
    assert_eq!(
        up["endpoints"],
        serde_json::json!([
            "https://github.com/yzhang2907/lackey/releases/latest/download/latest.json"
        ])
    );
    assert_eq!(up["windows"]["installMode"], "passive");
    assert!(up["pubkey"].as_str().is_some_and(|k| k.len() > 40));
}
