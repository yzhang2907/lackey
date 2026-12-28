//! Making the Vibe Key microphone the default input on Linux.

use lackey_i18n::tr;

use crate::error::Error;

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
fn vibe_source_from_pactl(ok: bool, stdout: &str, stderr: &str) -> Result<String, Error> {
    if !ok {
        let stderr = stderr.trim();
        return Err(Error::Rejected(tr!(
            "Could not look for microphones (pactl): {stderr}"
        )));
    }
    pick_vibe_source(stdout).ok_or_else(|| {
        Error::Rejected(tr!(
            "The device's microphone was not found. Turn the device on and try again."
        ))
    })
}

/// Linux: make the Vibe Key the system default input (both PipeWire and PulseAudio accept pactl).
#[tauri::command]
pub(crate) async fn set_default_audio_input() -> Result<String, Error> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = std::process::Command::new("pactl")
            .args(["list", "sources", "short"])
            .output()
            .map_err(|e| {
                let text =
                    tr!("Could not run pactl, which is needed to set the default microphone: {e}");
                Error::failed(text, e)
            })?;
        let name = vibe_source_from_pactl(
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        )?;
        let out = std::process::Command::new("pactl")
            .args(["set-default-source", &name])
            .output()?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stderr = stderr.trim();
            return Err(Error::Rejected(tr!(
                "Could not set the default microphone (pactl): {stderr}"
            )));
        }
        Ok(name)
    })
    .await
    .map_err(Error::other)?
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
        let source = |ok, stdout, stderr| {
            vibe_source_from_pactl(ok, stdout, stderr).map_err(|e| e.to_string())
        };
        assert_eq!(
            source(false, "", "Connection failure: Connection refused\n"),
            Err(
                "Could not look for microphones (pactl): Connection failure: Connection refused"
                    .to_string()
            )
        );
        assert_eq!(
            source(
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
            source(
                true,
                "2\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\n",
                ""
            ),
            Ok("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo".to_string())
        );
    }
}
