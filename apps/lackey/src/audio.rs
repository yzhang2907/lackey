//! Making the Vibe Key microphone the default input on Linux.

use lackey_i18n::tr;

/// Pick the Vibe Key input source from the output of `pactl list sources short` (name contains
/// AU05, excluding .monitor).
fn pick_vibe_source(list: &str) -> Option<String> {
    list.lines()
        .filter_map(|l| l.split('\t').nth(1))
        .find(|n| n.contains("AU05") && !n.ends_with(".monitor"))
        .map(str::to_string)
}

/// Interpret the result of `pactl list sources short`: say clearly when the sound service cannot be
/// reached, instead of passing it off as "microphone not found".
fn vibe_source_from_pactl(ok: bool, stdout: &str, stderr: &str) -> Result<String, String> {
    if !ok {
        let stderr = stderr.trim();
        return Err(tr!(
            "查找麦克风失败（pactl）：{stderr}",
            "Could not look for microphones (pactl): {stderr}",
            "マイクを検索できませんでした（pactl）：{stderr}"
        ));
    }
    pick_vibe_source(stdout).ok_or_else(|| {
        tr!(
            "没找到设备的麦克风。请先打开设备电源，再试一次。",
            "The device's microphone was not found. Turn the device on and try again.",
            "デバイスのマイクが見つかりません。デバイスの電源を入れて、もう一度お試しください。"
        )
    })
}

/// Linux: make the Vibe Key the system default input (both PipeWire and PulseAudio accept pactl).
#[tauri::command]
pub(crate) async fn set_default_audio_input() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = std::process::Command::new("pactl")
            .args(["list", "sources", "short"])
            .output()
            .map_err(|e| {
                tr!(
                    "无法运行 pactl，设置默认麦克风需要用到它：{e}",
                    "Could not run pactl, which is needed to set the default microphone: {e}",
                    "既定のマイクの設定に必要な pactl を実行できませんでした：{e}"
                )
            })?;
        let name = vibe_source_from_pactl(
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        )?;
        let out = std::process::Command::new("pactl")
            .args(["set-default-source", &name])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stderr = stderr.trim();
            return Err(tr!(
                "设置默认麦克风失败：{stderr}",
                "Could not set the default microphone (pactl): {stderr}",
                "既定のマイクに設定できませんでした（pactl）：{stderr}"
            ));
        }
        Ok(name)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_vibe_key_capture_source_and_skips_monitors() {
        let list = "94\talsa_output.platform-hdmi.monitor\tPipeWire\ts32le 2ch 48000Hz\tRUNNING\n\
                    4779424\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n\
                    4779425\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo.monitor\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n";
        assert_eq!(
            pick_vibe_source(list).as_deref(),
            Some("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo")
        );
        assert_eq!(
            pick_vibe_source("1\talsa_input.usb-Other-00.analog-stereo\tPipeWire\n"),
            None
        );
        assert_eq!(pick_vibe_source(""), None);
    }

    #[test]
    fn pactl_failures_report_the_real_reason() {
        // No language is set in tests, so backend messages are in the default English
        assert_eq!(
            vibe_source_from_pactl(false, "", "Connection failure: Connection refused\n"),
            Err(
                "Could not look for microphones (pactl): Connection failure: Connection refused"
                    .to_string()
            )
        );
        assert_eq!(
            vibe_source_from_pactl(
                true,
                "1\talsa_input.usb-Other-00.analog-stereo\tPipeWire\n",
                ""
            ),
            Err(
                "The device's microphone was not found. Turn the device on and try again."
                    .to_string()
            )
        );
        assert_eq!(
            vibe_source_from_pactl(
                true,
                "2\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\n",
                ""
            ),
            Ok("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo".to_string())
        );
    }
}
