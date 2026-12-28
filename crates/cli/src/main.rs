//! `lackey` command line: enumerate receivers, query status, read and write the key table, monitor
//! the vendor channel.
//!
//! Read commands are always safe; `set-key` writes persistently to the device and automatically
//! verifies by reading back.

mod run;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use lackey_hid::{HidApi, Transport, enumerate};
use lackey_proto::frame::Plaintext;
use lackey_proto::{
    Control, EntryKind, KeyConfigReply, KeyEntry, MouseButton, MouseCode, VendorKeyEvent, status,
};

const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Parser)]
#[command(
    name = "lackey",
    version,
    about = "Command-line tool for the Ulanzi Vibe Key (AU05)"
)]
struct Cli {
    /// Select a receiver by USB serial number when there is more than one.
    #[arg(long, global = true)]
    serial: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the vendor-channel interfaces found.
    List,
    /// Query the key unit's online state and battery.
    Status,
    /// Read the on-device key configuration of all six controls.
    Keys,
    /// Write one control's key configuration and verify by reading back (persists on the device).
    SetKey {
        /// Control index: 0 key 1, 1 key 2, 2 key 3, 3 knob press, 4 knob right, 5 knob left.
        index: u8,
        /// Entry type.
        kind: Kind,
        /// Keycode: a HID usage ID for the keyboard page (such as 0x28); button1–button5 / wheel-up
        /// / wheel-down or a number for the mouse page.
        code: String,
    },
    /// Monitor the vendor channel and print decoded frames; optionally send heartbeats to switch
    /// the device to vendor-event mode.
    Monitor {
        /// Send the Studio-specific heartbeat every 800 ms.
        #[arg(long)]
        heartbeat: bool,
        /// Seconds to listen; 0 means until Ctrl-C.
        #[arg(long, default_value_t = 30)]
        seconds: u64,
    },
    /// Read / write the light record (read-only without options; with options, writes and verifies
    /// by reading back).
    Lighting {
        /// Global mode: 0 all off, 1 all on, 2 working.
        #[arg(long)]
        mode: Option<u8>,
        /// All-on brightness, 0–20.
        #[arg(long)]
        brightness: Option<u8>,
        /// Light to change: 0 key 1, 1 key 2, 2 key 3, 3 knob.
        #[arg(long)]
        light: Option<u8>,
        /// Effect of that light: 0 off, 1 solid, 2 breathe.
        #[arg(long)]
        kind: Option<u8>,
        /// Brightness of that light, 0–20 (writes both solid and breathe brightness).
        #[arg(long)]
        light_brightness: Option<u8>,
        /// Work time of that light (how long the effect shows in working mode; 255 is roughly
        /// always on).
        #[arg(long)]
        work_time: Option<u8>,
    },
    /// Read / write the microphone capture switch.
    Mic {
        /// Write: true on, false off; read-only when omitted.
        #[arg(long)]
        enable: Option<bool>,
        /// Experimental: access byte of the write command (defaults to the encoding in proto).
        #[arg(long)]
        access: Option<u8>,
    },
    /// Export the device's six-slot table as host keymap JSON (edit it, then load it with `run
    /// --config`).
    ExportKeymap,
    /// Experimental: send one plaintext frame (hex bytes) and print all replies received within 1
    /// second. Use only for read commands.
    Raw {
        /// Plaintext bytes, such as `01 06 37 01`.
        bytes: Vec<String>,
    },
    /// Headless daemon: heartbeat + vendor events → gestures → injection (Linux uinput).
    Run {
        /// HostProfile or HostKeymap JSON; defaults to the device's six-slot table.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Only print transitions, do not inject.
        #[arg(long)]
        dry_run: bool,
        /// Print every event and transition.
        #[arg(long, short)]
        verbose: bool,
        /// Minutes of idling before handing control back so the device can enter standby; 0 means
        /// never.
        #[arg(long, default_value_t = 5)]
        idle: u64,
    },
    /// Send the host take-control (on) or hand-back (off) command.
    Online {
        #[arg(value_enum)]
        state: OnOff,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    /// Keyboard page (0x02).
    Kb,
    /// Mouse page (0x07).
    Mouse,
    /// System / multimedia page (0x03); value range not verified.
    Sys,
}

#[derive(Clone, Copy, ValueEnum)]
enum OnOff {
    On,
    Off,
}

fn main() {
    // The command-line tool's own output is English only, so library messages (errors and so on)
    // use English too
    lackey_i18n::set(lackey_i18n::Lang::En);
    let level = if std::env::var_os("LACKEY_DEBUG").is_some() {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Warn
    };
    env_logger::Builder::new().filter_level(level).init();
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("✗ {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let api = HidApi::new()?;
    if let Command::List = cli.command {
        let devices = enumerate(&api);
        if devices.is_empty() {
            println!(
                "No Vibe Key receiver vendor channel found (VID fff1 / PID 00dd, usage page fffc)."
            );
            println!(
                "On Linux, make sure /dev/hidraw* is readable and writable; see packaging/linux/70-lackey.rules."
            );
        }
        for d in devices {
            println!(
                "{}  interface {}  usage page {:#06x}  serial {}",
                d.path.to_string_lossy(),
                d.interface,
                d.usage_page,
                d.serial.as_deref().unwrap_or("-")
            );
        }
        return Ok(());
    }
    let id = enumerate(&api)
        .into_iter()
        .find(|d| {
            cli.serial
                .as_ref()
                .is_none_or(|s| d.serial.as_deref() == Some(s))
        })
        .ok_or(lackey_hid::Error::NoDevice)?;
    let mut transport = Transport::open(&api, &id)?;
    transport.set_sink(Some(Box::new(|frame: &Plaintext| {
        println!("  (other frame) {}", describe(frame));
    })));
    match cli.command {
        Command::List => unreachable!(),
        Command::Status => {
            let online = transport.query_online(REPLY_TIMEOUT)?;
            println!(
                "Key unit online: {}",
                if online {
                    "yes"
                } else {
                    "no (the receiver answered, status=0)"
                }
            );
            match transport.query_battery(REPLY_TIMEOUT) {
                Ok(b) => println!(
                    "Battery: {}  voltage {} mV  charging {}",
                    b.percent.map_or("unknown".to_string(), |p| format!("{p}%")),
                    b.millivolts,
                    b.charging
                        .map_or("unknown", |c| if c { "yes" } else { "no" })
                ),
                Err(lackey_hid::Error::Timeout) => {
                    println!("Battery: no reply (normal when the key unit is off)")
                }
                Err(e) => return Err(e.into()),
            }
        }
        Command::Keys => {
            println!("{:<6} {:<10} entries", "index", "control");
            for control in Control::ALL {
                let line = match transport.read_key(control.index(), REPLY_TIMEOUT) {
                    Ok(reply) => entries_text(&reply),
                    Err(lackey_hid::Error::Timeout) => "(no reply)".to_string(),
                    Err(e) => return Err(e.into()),
                };
                println!("{:<6} {:<10} {}", control.index(), control.name(), line);
            }
        }
        Command::Lighting {
            mode,
            brightness,
            light,
            kind,
            light_brightness,
            work_time,
        } => {
            use lackey_proto::settings;
            let read =
                |t: &mut Transport| -> Result<settings::Lighting, Box<dyn std::error::Error>> {
                    let f = t.transact(&settings::LIGHTING_REQUEST, REPLY_TIMEOUT, |f| {
                        settings::is_lighting_reply(f)
                    })?;
                    Ok(settings::parse_lighting(&f)?)
                };
            let current = read(&mut transport)?;
            println!("Current: {current:?}");
            let mut desired = current.clone();
            if let Some(m) = mode {
                desired.mode = m;
            }
            if let Some(b) = brightness {
                desired.brightness = b;
            }
            if let Some(i) = light {
                let slot = desired
                    .lights
                    .get_mut(usize::from(i))
                    .ok_or("light index must be 0–3")?;
                if let Some(k) = kind {
                    slot.kind = k;
                }
                if let Some(b) = light_brightness {
                    slot.always_on_brightness = b;
                    slot.breathe_brightness = b;
                }
                if let Some(w) = work_time {
                    slot.work_time = w;
                }
            }
            if desired == current {
                println!("Nothing to change.");
            } else {
                let writes = settings::lighting_writes(&desired, &current)?;
                for request in &writes {
                    transport.transact(request, REPLY_TIMEOUT, |f| {
                        settings::matches_lighting_write_reply(f, request)
                    })?;
                }
                let after = read(&mut transport)?;
                println!(
                    "Wrote {} commands, read back: {after:?}  {}",
                    writes.len(),
                    if after == desired {
                        "✓ matches"
                    } else {
                        "✗ differs from what was expected"
                    }
                );
            }
        }
        Command::Mic { enable, access } => {
            use lackey_proto::settings;
            let read = |t: &mut Transport| -> Result<bool, Box<dyn std::error::Error>> {
                let f = t.transact(&settings::MIC_ENABLE_REQUEST, REPLY_TIMEOUT, |f| {
                    settings::is_mic_enable_reply(f)
                })?;
                println!("  (raw capture read-back frame) {}", describe(&f));
                Ok(settings::parse_bool_reply(&f)?)
            };
            println!("Current capture: {}", read(&mut transport)?);
            if let Some(on) = enable {
                let mut frame = settings::mic_enable_write(on);
                if let Some(a) = access {
                    frame[3] = a;
                }
                println!(
                    "Write frame: {}",
                    frame
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                match transport.transact(&frame, REPLY_TIMEOUT, |f| f.len() >= 4 && f[2] == 0x2A) {
                    Ok(f) => println!("  (raw write reply frame) {}", describe(&f)),
                    Err(e) => println!("  (no reply to the write: {e})"),
                }
                std::thread::sleep(std::time::Duration::from_millis(150));
                println!("Capture after writing: {}", read(&mut transport)?);
            }
        }
        Command::SetKey { index, kind, code } => {
            let entry = parse_entry(kind, &code)?;
            let before = transport.read_key(index, REPLY_TIMEOUT)?;
            println!("Before: {}", entries_text(&before));
            let after = transport.write_key(index, &[entry], REPLY_TIMEOUT)?;
            println!(
                "After: {}  ✓ verified by reading back",
                entries_text(&after)
            );
        }
        Command::Monitor { heartbeat, seconds } => {
            let start = Instant::now();
            let mut last_heartbeat: Option<Instant> = None;
            println!(
                "Listening {}{}…",
                if seconds == 0 {
                    "until Ctrl-C".to_string()
                } else {
                    format!("{seconds} s")
                },
                if heartbeat {
                    ", sending heartbeats"
                } else {
                    ""
                }
            );
            transport.set_sink(Some(Box::new(move |frame: &Plaintext| {
                println!(
                    "{:8.3}s  {}",
                    start.elapsed().as_secs_f64(),
                    describe(frame)
                );
            })));
            while seconds == 0 || start.elapsed() < Duration::from_secs(seconds) {
                if heartbeat
                    && last_heartbeat.is_none_or(|t| t.elapsed() >= Duration::from_millis(800))
                {
                    transport.heartbeat()?;
                    last_heartbeat = Some(Instant::now());
                }
                transport.pump(Duration::from_millis(200))?;
            }
            if heartbeat {
                println!("Heartbeats sent: {}", transport.heartbeats_sent());
            }
        }
        Command::Raw { bytes } => {
            let frame: Vec<u8> = bytes
                .iter()
                .map(|b| u8::from_str_radix(b.trim_start_matches("0x"), 16))
                .collect::<Result<_, _>>()?;
            println!(
                "Sent: {}",
                frame
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let cmd = frame.get(2).copied().unwrap_or(0);
            match transport.transact(&frame, REPLY_TIMEOUT, |f| f.len() >= 3 && f[2] == cmd) {
                Ok(f) => println!("Reply: {}", describe(&f)),
                Err(e) => println!("No matching reply: {e}"),
            }
        }
        Command::ExportKeymap => {
            let keymap = run::keymap_from_device(&mut transport)?;
            let bytes = keymap.to_json()?;
            let value: serde_json::Value = serde_json::from_slice(&bytes)?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        Command::Run {
            config,
            dry_run,
            verbose,
            idle,
        } => {
            // The service opens the receiver itself; release the handle opened here for the other
            // commands first.
            drop(transport);
            run::run(run::Options {
                config,
                dry_run,
                verbose,
                serial: cli.serial.clone(),
                idle_minutes: idle,
            })?;
        }
        Command::Online { state } => {
            transport.set_software_online(matches!(state, OnOff::On))?;
            println!(
                "Sent the software {} command",
                if matches!(state, OnOff::On) {
                    "online"
                } else {
                    "offline"
                }
            );
        }
    }
    Ok(())
}

fn parse_entry(kind: Kind, code: &str) -> Result<KeyEntry, String> {
    let number = |text: &str| -> Result<u8, String> {
        let parsed = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            Some(hex) => u8::from_str_radix(hex, 16),
            None => text.parse::<u8>(),
        };
        parsed.map_err(|_| format!("cannot parse keycode: {text}"))
    };
    Ok(match kind {
        Kind::Kb => KeyEntry::keyboard(number(code)?),
        Kind::Sys => KeyEntry {
            kind: EntryKind::System,
            code: number(code)?,
            sign: false,
        },
        Kind::Mouse => {
            let mouse = match code.to_ascii_lowercase().as_str() {
                "wheel-up" | "wheelup" => MouseCode::WheelUp,
                "wheel-down" | "wheeldown" => MouseCode::WheelDown,
                other => match other.strip_prefix("button") {
                    Some(n) => MouseCode::Button(
                        n.parse()
                            .ok()
                            .and_then(MouseButton::from_number)
                            .ok_or_else(|| {
                                format!("no such mouse button: {code} (use button1 to button5)")
                            })?,
                    ),
                    None => MouseCode::from_code(number(code)?)
                        .ok_or(format!("the mouse page has no keycode {code}"))?,
                },
            };
            KeyEntry::mouse(mouse)
        }
    })
}

fn entries_text(reply: &KeyConfigReply) -> String {
    if reply.entries.is_empty() {
        return "not configured".to_string();
    }
    reply
        .entries
        .iter()
        .map(entry_text)
        .collect::<Vec<_>>()
        .join(" + ")
}

fn entry_text(entry: &KeyEntry) -> String {
    let sign = if entry.sign { " sign" } else { "" };
    match entry.kind {
        EntryKind::Keyboard => format!("keyboard {:#04x}{sign}", entry.code),
        EntryKind::System => format!("system/multimedia {:#04x}{sign}", entry.code),
        EntryKind::Mouse => match entry.mouse_code() {
            Some(MouseCode::Button(button)) => format!("mouse button {}{sign}", button.number()),
            Some(MouseCode::WheelUp) => format!("wheel ↑{sign}"),
            Some(MouseCode::WheelDown) => format!("wheel ↓{sign}"),
            None => format!("mouse {:#04x}{sign}", entry.code),
        },
        EntryKind::Other(kind) => format!("type {kind:#04x} keycode {:#04x}{sign}", entry.code),
    }
}

fn describe(frame: &Plaintext) -> String {
    let hex = frame[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(event) = VendorKeyEvent::decode(frame) {
        return format!(
            "key event {} {}  [{hex}]",
            event.control.name(),
            if event.pressed { "down" } else { "up" }
        );
    }
    if status::is_online_reply(frame) {
        return format!("online state {:?}  [{hex}]", status::parse_online(frame));
    }
    if status::is_battery_reply(frame) {
        return format!("battery {:?}  [{hex}]", status::parse_battery(frame));
    }
    if frame[0] & 0x1F == 0x0B {
        return format!("notice subtype {:#04x}  [{hex}]", frame[1]);
    }
    format!("cmd {:#04x}  [{hex}]", frame[0] & 0x1F)
}
