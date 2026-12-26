//! Handle that starts, commands and stops the device thread.

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::snapshot::initial_snapshot;
use crate::worker::Worker;
use crate::{Backends, Command, Config, Event, Snapshot};

/// Handle to a running service.
pub struct Service {
    commands: Sender<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    /// Start the device thread. `on_event` is called on the device thread and must return quickly.
    pub fn spawn(
        config: Config,
        backends: Backends,
        on_event: Box<dyn Fn(Event) + Send>,
    ) -> Service {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(initial_snapshot(&config)));
        let shared = snapshot.clone();
        let thread = std::thread::Builder::new()
            .name("lackey-device".into())
            .spawn(move || {
                let mut worker = Worker::new(config, backends, rx, shared, on_event);
                worker.run();
            })
            .expect("could not create the device thread");
        Service {
            commands: tx,
            snapshot,
            thread: Some(thread),
        }
    }

    /// A copy of the current snapshot.
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Send a command; returns `false` if the thread has exited.
    pub fn send(&self, command: Command) -> bool {
        self.commands.send(command).is_ok()
    }

    /// Stop and wait for the thread to finish.
    pub fn stop(mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
