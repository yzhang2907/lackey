//! The key table stored on the device: read it, and write the base layer into it.

use lackey_host::HostAction;
use lackey_i18n::tr;
use lackey_runtime::Command;
use tauri::State;

use crate::service::{ask, service_not_running, App};

/// The device's six-slot table: `(index, [(type, code)])`.
type DeviceKeys = Vec<(u8, Vec<(u8, u8)>)>;

#[tauri::command]
pub(crate) async fn read_device_keys(state: State<'_, App>) -> Result<DeviceKeys, String> {
    let replies = ask(&state, Command::ReadKeys, 12)??;
    Ok(replies
        .into_iter()
        .map(|r| {
            (
                r.index,
                r.entries.iter().map(|e| (e.kind.byte(), e.code)).collect(),
            )
        })
        .collect())
}

/// Write the base layer's press entries of the six controls into the device's own table, so the
/// device emits them directly when the app is not running. Only pure keyboard / mouse page entries
/// are written; controls with other actions (apps, macros, halos, pointer) keep the device's
/// current value.
#[tauri::command]
pub(crate) async fn write_device_keys(state: State<'_, App>) -> Result<Vec<String>, String> {
    let map = {
        let guard = state.service.lock().map_err(|e| e.to_string())?;
        let service = guard.as_ref().ok_or_else(service_not_running)?;
        service.snapshot().keymap.ok_or_else(|| {
            tr!(
                "还没有读到键位",
                "No keymap yet",
                "まだキーマップがありません"
            )
        })?
    };
    let mut report = Vec::new();
    for control in &map.controls {
        let name = lackey_proto::Control::name_of(control.index);
        let Some(HostAction::Keyboard(entries)) = Some(control.effective_press()) else {
            report.push(tr!(
                "{name}：设备只能保存按键和鼠标键，所以设备上原来的按键不变",
                "{name}: the device can store only keys and mouse buttons, so it keeps its current key",
                "{name}：キーやマウスボタン以外の動作のため、デバイスのキーは変更していません"
            ));
            continue;
        };
        let entries: Vec<lackey_proto::KeyEntry> = entries
            .iter()
            .filter(|e| e.code != 0 || e.kind != 2)
            .map(|e| lackey_proto::KeyEntry::from_bytes(e.kind, e.code))
            .collect();
        let entries = if entries.is_empty() {
            vec![lackey_proto::KeyEntry::keyboard(0x01)]
        } else {
            entries
        };
        if entries.len() > lackey_proto::keyconfig::MAX_ENTRIES {
            let max = lackey_proto::keyconfig::MAX_ENTRIES;
            report.push(tr!(
                "{name}：超过 {max} 个按键，已跳过",
                "{name}: more than {max} keys, skipped",
                "{name}：キーが {max} 個を超えるためスキップしました"
            ));
            continue;
        }
        match ask(
            &state,
            |tx| Command::WriteKey(control.index, entries, tx),
            12,
        )? {
            Ok(_) => report.push(tr!(
                "{name}：已写入",
                "{name}: copied",
                "{name}：書き込みました"
            )),
            Err(e) => report.push(tr!(
                "{name}：写入失败：{e}",
                "{name}: copying failed: {e}",
                "{name}：書き込めませんでした：{e}"
            )),
        }
    }
    Ok(report)
}
