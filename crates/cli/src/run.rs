//! `lackey run`: headless daemon built on the device service in `lackey-runtime`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use lackey_hid::Transport;
use lackey_host::{HostKeymap, HostProfile};
use lackey_runtime::{Backends, Config, Event, Service};

/// Run options.
pub struct Options {
    /// Config file (`HostProfile` or `HostKeymap` JSON); defaults to the device's six-slot table.
    pub config: Option<PathBuf>,
    /// Only print, do not inject.
    pub dry_run: bool,
    /// Print every event.
    pub verbose: bool,
    /// Receiver serial number.
    pub serial: Option<String>,
    /// Minutes of idling before handing control back; 0 means never.
    pub idle_minutes: u64,
}

fn load_config(path: &PathBuf) -> Result<HostKeymap, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    match HostProfile::from_json(&bytes) {
        Ok(profile) => {
            println!("Loaded config \"{}\"", profile.name);
            Ok(profile.keymap)
        }
        Err(_) => Ok(HostKeymap::from_json(&bytes)?),
    }
}

/// Read the device's six-slot table and generate a base host mapping (used by `export-keymap`).
pub fn keymap_from_device(
    transport: &mut Transport,
) -> Result<HostKeymap, Box<dyn std::error::Error>> {
    lackey_runtime::read_keymap(transport)
}

/// Block and run until Ctrl-C.
pub fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let keymap = match &options.config {
        Some(path) => Some(load_config(path)?),
        None => {
            println!("No config given; using the device's six-slot table as the host mapping.");
            None
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst))?;
    }
    let verbose = options.verbose;
    let service = Service::spawn(
        Config {
            keymap,
            dry_run: options.dry_run,
            serial: options.serial,
            idle_timeout: (options.idle_minutes > 0)
                .then(|| Duration::from_secs(options.idle_minutes * 60)),
            halo_timeout: lackey_runtime::HALO_TIMEOUT,
            startup_error: None,
        },
        Backends::platform(),
        Box::new(move |event| match event {
            Event::Connected => println!("Receiver connected; the host has taken control."),
            Event::Disconnected => println!("Receiver disconnected; waiting to reconnect…"),
            Event::Key(e, t) if verbose => {
                println!(
                    "{t:8.3}s  {} {}",
                    e.control.name(),
                    if e.pressed { "down" } else { "up" }
                );
            }
            Event::Transitions(list) if verbose => {
                for t in list {
                    println!("           → {t:?}");
                }
            }
            Event::Battery(b) if verbose => {
                println!("           battery {:?}% {} mV", b.percent, b.millivolts)
            }
            Event::Paused => println!(
                "Idle timeout; control handed back. It resumes automatically on device activity."
            ),
            Event::Resumed => println!("Activity detected; control taken again."),
            Event::Error(text) => eprintln!("✗ {text}"),
            Event::Stopped => println!("Lackey stopped talking to the device. Restart Lackey.."),
            _ => {}
        }),
    );
    println!(
        "Daemon running; press Ctrl-C to quit.{}",
        if options.dry_run {
            " (print only, no injection)"
        } else {
            ""
        }
    );
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("Quitting: releasing all keys, stopping the heartbeat, handing control back.");
    let snapshot = service.snapshot();
    service.stop();
    println!(
        "Quit. Heartbeats {}, echoes {}, injected edges {}.",
        snapshot.heartbeats, snapshot.echoes, snapshot.injected
    );
    Ok(())
}
