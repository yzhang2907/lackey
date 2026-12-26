//! Device status, information, lights and power settings for the UI.

use lackey_i18n::tr;
use lackey_proto::{IndicatorLight, Lighting};
use lackey_runtime::{Command, DeviceInfo, PowerInfo, Snapshot};
use serde::Serialize;
use tauri::State;

use crate::service::{ask, service_not_running, App};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiSnapshot {
    connected: bool,
    online: Option<bool>,
    battery: Option<(Option<u8>, u16, Option<bool>)>,
    heartbeats: u64,
    echoes: u64,
    injected: u64,
    last_error: Option<String>,
    config_path: String,
    paused: bool,
    standby: Option<bool>,
    link: Option<bool>,
    idle_minutes: u64,
    /// MO layers currently held, bottom to top.
    active_layers: Vec<u8>,
    effective_lighting: Option<lackey_host::LayerLighting>,
    /// App version (Cargo.toml), shown in the "About" row of the settings page.
    version: String,
}

impl UiSnapshot {
    fn from(s: Snapshot, config_path: &std::path::Path) -> UiSnapshot {
        UiSnapshot {
            connected: s.connected,
            online: s.online,
            battery: s.battery.map(|b| (b.percent, b.millivolts, b.charging)),
            heartbeats: s.heartbeats,
            echoes: s.echoes,
            injected: s.injected,
            last_error: s.last_error,
            config_path: config_path.display().to_string(),
            paused: s.paused,
            standby: s.standby,
            link: s.link,
            idle_minutes: 0,
            active_layers: s.active_layers,
            effective_lighting: s.effective_lighting,
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

#[tauri::command]
pub(crate) fn snapshot(state: State<'_, App>) -> Result<UiSnapshot, String> {
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(service_not_running)?;
    Ok(UiSnapshot::from(service.snapshot(), &state.config_path))
}

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiLight {
    kind: u8,
    work_time: u8,
    breathe_level: u8,
    breathe_brightness: u8,
    always_on_brightness: u8,
}

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiLighting {
    mode: u8,
    brightness: u8,
    lights: Vec<UiLight>,
}

impl From<Lighting> for UiLighting {
    fn from(l: Lighting) -> UiLighting {
        UiLighting {
            mode: l.mode,
            brightness: l.brightness,
            lights: l
                .lights
                .iter()
                .map(|x| UiLight {
                    kind: x.kind,
                    work_time: x.work_time,
                    breathe_level: x.breathe_level,
                    breathe_brightness: x.breathe_brightness,
                    always_on_brightness: x.always_on_brightness,
                })
                .collect(),
        }
    }
}

impl TryFrom<UiLighting> for Lighting {
    type Error = String;
    fn try_from(u: UiLighting) -> Result<Lighting, String> {
        if u.lights.len() != 4 {
            return Err(tr!(
                "灯光设置必须包含 4 盏灯",
                "The light settings must include all four lights",
                "ライトの設定は 4 つ分すべて必要です"
            ));
        }
        let light = |x: &UiLight| IndicatorLight {
            kind: x.kind,
            work_time: x.work_time,
            breathe_level: x.breathe_level,
            breathe_brightness: x.breathe_brightness,
            always_on_brightness: x.always_on_brightness,
        };
        Ok(Lighting {
            mode: u.mode,
            brightness: u.brightness,
            lights: [
                light(&u.lights[0]),
                light(&u.lights[1]),
                light(&u.lights[2]),
                light(&u.lights[3]),
            ],
        })
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiDeviceInfo {
    firmware: Option<String>,
    dongle_firmware: Option<String>,
    noise_reduction: Option<[u8; 4]>,
    lighting: Option<UiLighting>,
    errors: Vec<String>,
}

impl From<DeviceInfo> for UiDeviceInfo {
    fn from(i: DeviceInfo) -> UiDeviceInfo {
        UiDeviceInfo {
            firmware: i.firmware,
            dongle_firmware: i.dongle_firmware,
            noise_reduction: i.noise_reduction,
            lighting: i.lighting.map(UiLighting::from),
            errors: i.errors,
        }
    }
}

#[tauri::command]
pub(crate) async fn device_info(state: State<'_, App>) -> Result<UiDeviceInfo, String> {
    ask(&state, Command::QueryInfo, 12).map(UiDeviceInfo::from)
}

#[tauri::command]
pub(crate) async fn set_lighting(
    state: State<'_, App>,
    lighting: UiLighting,
) -> Result<UiLighting, String> {
    let desired = Lighting::try_from(lighting)?;
    let result = ask(&state, |tx| Command::SetLighting(desired, tx), 20)??;
    Ok(result.into())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiPower {
    standby: Option<bool>,
    standby_delay: Option<u32>,
    sleep_delay: Option<u32>,
    mic_enabled: Option<bool>,
    noise_reduction: Option<u8>,
    errors: Vec<String>,
}

impl From<PowerInfo> for UiPower {
    fn from(p: PowerInfo) -> UiPower {
        UiPower {
            standby: p.standby,
            standby_delay: p.standby_delay,
            sleep_delay: p.sleep_delay,
            mic_enabled: p.mic_enabled,
            noise_reduction: p.noise_reduction.map(|n| n.level),
            errors: p.errors,
        }
    }
}

#[tauri::command]
pub(crate) async fn power_info(state: State<'_, App>) -> Result<UiPower, String> {
    ask(&state, Command::QueryPower, 15).map(UiPower::from)
}

#[tauri::command]
pub(crate) async fn set_sleep_delay(state: State<'_, App>, seconds: u32) -> Result<u32, String> {
    ask(&state, |tx| Command::SetSleepDelay(seconds, tx), 15)?
}

#[tauri::command]
pub(crate) async fn set_standby_delay(state: State<'_, App>, seconds: u32) -> Result<u32, String> {
    ask(&state, |tx| Command::SetStandbyDelay(seconds, tx), 15)?
}

#[tauri::command]
pub(crate) async fn set_noise_reduction(state: State<'_, App>, level: u8) -> Result<u8, String> {
    ask(&state, |tx| Command::SetNoiseReduction(level, tx), 15)?.map(|n| n.level)
}
