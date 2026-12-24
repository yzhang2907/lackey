//! Runner for non-keyboard actions: switching apps and sequential macros.
//!
//! All steps advance piecemeal on the device thread; at most one action per control and eight in
//! total. Time is injected by the caller; app launching is abstracted by [`Launcher`], with
//! platform backends in `halokey-wm`. Corresponds line by line to olanzi's `HostActionRunner`.

use std::sync::{Arc, Mutex};

use crate::action::{ApplicationTarget, HostAction, KeyEntry, MacroStep};
use crate::Error;

/// Reserved "control" number for macro keys, so they do not compete with the six real controls for
/// the same key.
pub const KEYBOARD_OWNER: u8 = 0xFF;
/// Maximum number of queued actions overall.
pub const MAX_QUEUED: usize = 8;
/// Longest wait for an app to reach the foreground (seconds).
pub const ACTIVATION_TIMEOUT: f64 = 5.0;
/// How long a macro key is held (seconds).
pub const KEY_PULSE: f64 = 0.04;

/// State of one app activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationState {
    Pending,
    Launched,
    Failed,
    Cancelled,
}

/// Handle to a launch result: the backend calls [`complete`](Self::complete) when done, and the
/// runner calls [`cancel`](Self::cancel) to cancel.
#[derive(Debug, Clone, Default)]
pub struct Activation(Arc<Mutex<Option<ActivationState>>>);

impl Activation {
    /// A new pending activation.
    pub fn pending() -> Activation {
        Activation(Arc::new(Mutex::new(Some(ActivationState::Pending))))
    }

    /// Current state.
    pub fn state(&self) -> ActivationState {
        self.0
            .lock()
            .map(|s| s.unwrap_or(ActivationState::Pending))
            .unwrap_or(ActivationState::Failed)
    }

    /// The backend reports success or failure; only takes effect while pending.
    pub fn complete(&self, success: bool) {
        if let Ok(mut s) = self.0.lock() {
            if *s == Some(ActivationState::Pending) {
                *s = Some(if success {
                    ActivationState::Launched
                } else {
                    ActivationState::Failed
                });
            }
        }
    }

    /// The runner cancels.
    pub fn cancel(&self) {
        if let Ok(mut s) = self.0.lock() {
            *s = Some(ActivationState::Cancelled);
        }
    }
}

/// Platform app launching and foreground queries.
pub trait Launcher {
    /// Start bringing the target app to the foreground; returns a handle immediately.
    fn launch(&mut self, target: &ApplicationTarget) -> Activation;
    /// Whether the target is the current foreground app.
    fn is_frontmost(&mut self, target: &ApplicationTarget) -> bool;
    /// Advance background work (polling windows and so on); does nothing by default.
    fn poll(&mut self) {}
}

impl<L: Launcher + ?Sized> Launcher for Box<L> {
    fn launch(&mut self, target: &ApplicationTarget) -> Activation {
        (**self).launch(target)
    }
    fn is_frontmost(&mut self, target: &ApplicationTarget) -> bool {
        (**self).is_frontmost(target)
    }
    fn poll(&mut self) {
        (**self).poll()
    }
}

/// Emission interface for macro keys: press a set of entries, release the entries pressed last.
pub trait MacroKeys {
    /// Callback error type.
    type Error;
    /// Press.
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Self::Error>;
    /// Release the entries pressed last; must also succeed when nothing is pressed.
    fn release(&mut self) -> Result<(), Self::Error>;
}

/// Runner error; `E` is the key callback's error type.
#[derive(Debug)]
pub enum RunError<E> {
    /// The app did not reach the foreground in time.
    ActivationFailed,
    /// The foreground app changed, and the current macro was stopped to avoid sending to another
    /// window.
    ForegroundChanged,
    /// The key callback failed.
    Callback(E),
}

impl<E: std::fmt::Display> std::fmt::Display for RunError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::ActivationFailed => f.write_str(&halokey_i18n::tr!(
                "应用程序未能切换到前台，已停止当前宏。",
                "The application could not be brought to the front; the macro was stopped.",
                "アプリを前面に切り替えられなかったため、マクロを停止しました。"
            )),
            RunError::ForegroundChanged => f.write_str(&halokey_i18n::tr!(
                "前台应用已改变，已停止当前宏以避免发送到其他窗口。",
                "The foreground app changed; the macro was stopped so it would not type into another window.",
                "前面のアプリが変わったため、別のウィンドウに送らないようマクロを停止しました。"
            )),
            RunError::Callback(e) => write!(f, "{e}"),
        }
    }
}

impl<E: std::fmt::Debug + std::fmt::Display> std::error::Error for RunError<E> {}

#[derive(Debug)]
struct Work {
    index: u8,
    steps: Vec<MacroStep>,
}

#[derive(Debug)]
enum Wait {
    Delay(f64),
    Release(f64),
    Application(ApplicationTarget, Activation, f64),
}

/// Action runner.
#[derive(Debug)]
pub struct ActionRunner<L: Launcher> {
    queue: Vec<Work>,
    current: Option<Work>,
    waiting: Option<Wait>,
    expected_foreground: Option<ApplicationTarget>,
    launcher: L,
}

impl<L: Launcher> ActionRunner<L> {
    /// Create.
    pub fn new(launcher: L) -> ActionRunner<L> {
        ActionRunner {
            queue: Vec::new(),
            current: None,
            waiting: None,
            expected_foreground: None,
            launcher,
        }
    }

    /// Access the launcher.
    pub fn launcher_mut(&mut self) -> &mut L {
        &mut self.launcher
    }

    /// Whether any action is running or queued.
    pub fn is_busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }

    /// Queue an action; returns `Ok(false)` if the control already has an action or the queue is
    /// full.
    pub fn enqueue(&mut self, index: u8, action: HostAction) -> Result<bool, Error> {
        action.validate()?;
        let total = self.queue.len() + usize::from(self.current.is_some());
        if self.current.as_ref().is_some_and(|w| w.index == index)
            || self.queue.iter().any(|w| w.index == index)
            || total >= MAX_QUEUED
        {
            return Ok(false);
        }
        let steps = match action {
            HostAction::Keyboard(entries) => vec![MacroStep::Keyboard(entries)],
            HostAction::Application(target) => vec![MacroStep::Application(target)],
            HostAction::Macro(steps) => steps,
            HostAction::Library(_) => return Err(Error::MissingLibraryAction),
            HostAction::MomentaryLayer(_)
            | HostAction::ToggleLayer(_)
            | HostAction::ToLayer(_)
            | HostAction::OneShotLayer(_)
            | HostAction::PointerMove(_)
            | HostAction::Scroll(_)
            | HostAction::Halo(_) => return Err(Error::NotQueueable),
        };
        self.queue.push(Work { index, steps });
        Ok(true)
    }

    /// Cancel everything, including app activations being waited for.
    pub fn cancel(&mut self) {
        if let Some(Wait::Application(_, activation, _)) = &self.waiting {
            activation.cancel();
        }
        self.waiting = None;
        self.current = None;
        self.queue.clear();
        self.expected_foreground = None;
    }

    /// Advance one step. On failure, cancel everything, try to release the keys, then return the
    /// error.
    pub fn pump<K: MacroKeys>(&mut self, now: f64, keys: &mut K) -> Result<(), RunError<K::Error>> {
        self.launcher.poll();
        match self.advance(now, keys) {
            Ok(()) => Ok(()),
            Err(e) => {
                // After a key failure, or after the user switches away from the foreground app, the
                // backlog of actions must not continue.
                self.cancel();
                let _ = keys.release();
                Err(e)
            }
        }
    }

    fn advance<K: MacroKeys>(&mut self, now: f64, keys: &mut K) -> Result<(), RunError<K::Error>> {
        // Keep checking while waiting too; if the user switches away and back, a macro that has
        // already lost its target must not come back to life.
        if let Some(expected) = self.expected_foreground.clone() {
            if !self.launcher.is_frontmost(&expected) {
                return Err(RunError::ForegroundChanged);
            }
        }
        if let Some(waiting) = &self.waiting {
            match waiting {
                Wait::Delay(deadline) => {
                    if now < *deadline {
                        return Ok(());
                    }
                }
                Wait::Release(deadline) => {
                    if now < *deadline {
                        return Ok(());
                    }
                    keys.release().map_err(RunError::Callback)?;
                }
                Wait::Application(target, activation, deadline) => match activation.state() {
                    ActivationState::Failed | ActivationState::Cancelled => {
                        return Err(RunError::ActivationFailed)
                    }
                    ActivationState::Pending => {
                        if now >= *deadline {
                            return Err(RunError::ActivationFailed);
                        }
                        return Ok(());
                    }
                    ActivationState::Launched => {
                        let target = target.clone();
                        if !self.launcher.is_frontmost(&target) {
                            if now >= *deadline {
                                return Err(RunError::ActivationFailed);
                            }
                            return Ok(());
                        }
                        self.expected_foreground = Some(target);
                    }
                },
            }
            self.waiting = None;
        }
        if self.current.as_ref().is_some_and(|w| w.steps.is_empty()) {
            self.current = None;
            self.expected_foreground = None;
        }
        if self.current.is_none() {
            if self.queue.is_empty() {
                return Ok(());
            }
            self.current = Some(self.queue.remove(0));
        }
        let Some(current) = self.current.as_mut() else {
            return Ok(());
        };
        if current.steps.is_empty() {
            return Ok(());
        }
        let step = current.steps.remove(0);
        match step {
            MacroStep::Delay(duration) => self.waiting = Some(Wait::Delay(now + duration)),
            MacroStep::Application(target) => {
                self.expected_foreground = None;
                let activation = self.launcher.launch(&target);
                self.waiting = Some(Wait::Application(
                    target,
                    activation,
                    now + ACTIVATION_TIMEOUT,
                ));
            }
            MacroStep::Keyboard(entries) => {
                if let Some(expected) = self.expected_foreground.clone() {
                    if !self.launcher.is_frontmost(&expected) {
                        return Err(RunError::ForegroundChanged);
                    }
                }
                keys.press(&entries).map_err(RunError::Callback)?;
                self.waiting = Some(Wait::Release(now + KEY_PULSE));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeState {
        activations: Vec<Activation>,
        frontmost: Option<ApplicationTarget>,
        launches: usize,
    }

    #[derive(Clone, Default)]
    struct FakeLauncher(Rc<RefCell<FakeState>>);

    impl Launcher for FakeLauncher {
        fn launch(&mut self, _target: &ApplicationTarget) -> Activation {
            let a = Activation::pending();
            let mut s = self.0.borrow_mut();
            s.activations.push(a.clone());
            s.launches += 1;
            a
        }
        fn is_frontmost(&mut self, target: &ApplicationTarget) -> bool {
            self.0.borrow().frontmost.as_ref() == Some(target)
        }
    }

    fn target(name: &str) -> ApplicationTarget {
        ApplicationTarget {
            bundle_identifier: format!("com.example.{name}"),
            path: String::new(),
            name: name.into(),
        }
    }
    fn key() -> Vec<KeyEntry> {
        vec![KeyEntry::new(0x04)]
    }

    struct Log(Rc<RefCell<Vec<String>>>);

    impl MacroKeys for Log {
        type Error = String;
        fn press(&mut self, entries: &[KeyEntry]) -> Result<(), String> {
            self.0.borrow_mut().push(format!(
                "press {:?}",
                entries.iter().map(|k| k.code).collect::<Vec<_>>()
            ));
            Ok(())
        }
        fn release(&mut self) -> Result<(), String> {
            self.0.borrow_mut().push("release".into());
            Ok(())
        }
    }

    fn pump(
        runner: &mut ActionRunner<FakeLauncher>,
        now: f64,
        log: &Log,
    ) -> Result<(), RunError<String>> {
        let mut keys = Log(log.0.clone());
        runner.pump(now, &mut keys)
    }

    #[test]
    fn macro_waits_for_activation_then_delay_and_pulses_in_order() {
        let launcher = FakeLauncher::default();
        let state = launcher.0.clone();
        let mut runner = ActionRunner::new(launcher);
        let log = Log(Rc::new(RefCell::new(Vec::new())));
        let editor = target("editor");
        assert!(runner
            .enqueue(
                0,
                HostAction::Macro(vec![
                    MacroStep::Application(editor.clone()),
                    MacroStep::Delay(0.2),
                    MacroStep::Keyboard(key())
                ])
            )
            .unwrap());
        pump(&mut runner, 0.0, &log).unwrap();
        assert_eq!(state.borrow().launches, 1);
        pump(&mut runner, 1.0, &log).unwrap();
        assert!(log.0.borrow().is_empty());
        state.borrow().activations[0].complete(true);
        pump(&mut runner, 1.1, &log).unwrap();
        assert!(
            log.0.borrow().is_empty(),
            "no keys are sent while the app is launched but not yet in the foreground"
        );
        state.borrow_mut().frontmost = Some(editor.clone());
        pump(&mut runner, 1.2, &log).unwrap(); // activation done, entering the delay
        pump(&mut runner, 1.3, &log).unwrap();
        assert!(log.0.borrow().is_empty());
        pump(&mut runner, 1.4, &log).unwrap(); // delay over, press
        assert_eq!(*log.0.borrow(), vec!["press [4]"]);
        pump(&mut runner, 1.43, &log).unwrap();
        assert_eq!(log.0.borrow().len(), 1);
        pump(&mut runner, 1.44, &log).unwrap();
        assert_eq!(*log.0.borrow(), vec!["press [4]", "release"]);
        pump(&mut runner, 2.0, &log).unwrap();
        assert!(!runner.is_busy());
    }

    #[test]
    fn failed_or_timed_out_activation_never_sends_macro_keys() {
        for fail_explicitly in [true, false] {
            let launcher = FakeLauncher::default();
            let state = launcher.0.clone();
            let mut runner = ActionRunner::new(launcher);
            let log = Log(Rc::new(RefCell::new(Vec::new())));
            runner
                .enqueue(
                    1,
                    HostAction::Macro(vec![
                        MacroStep::Application(target("x")),
                        MacroStep::Keyboard(key()),
                    ]),
                )
                .unwrap();
            pump(&mut runner, 0.0, &log).unwrap();
            let result = if fail_explicitly {
                state.borrow().activations[0].complete(false);
                pump(&mut runner, 0.5, &log)
            } else {
                pump(&mut runner, 4.9, &log).unwrap();
                pump(&mut runner, 5.0, &log)
            };
            assert!(matches!(result, Err(RunError::ActivationFailed)));
            assert_eq!(
                *log.0.borrow(),
                vec!["release"],
                "after a failure only one release is sent, and no keys"
            );
            assert!(!runner.is_busy());
        }
    }

    #[test]
    fn foreground_change_aborts_before_later_key_and_cancel_ignores_late_activation() {
        let launcher = FakeLauncher::default();
        let state = launcher.0.clone();
        let mut runner = ActionRunner::new(launcher);
        let log = Log(Rc::new(RefCell::new(Vec::new())));
        let editor = target("editor");
        runner
            .enqueue(
                0,
                HostAction::Macro(vec![
                    MacroStep::Application(editor.clone()),
                    MacroStep::Keyboard(key()),
                    MacroStep::Delay(0.1),
                    MacroStep::Keyboard(key()),
                ]),
            )
            .unwrap();
        pump(&mut runner, 0.0, &log).unwrap();
        state.borrow().activations[0].complete(true);
        state.borrow_mut().frontmost = Some(editor.clone());
        pump(&mut runner, 0.1, &log).unwrap(); // in the foreground, the first key is pressed at once
        assert_eq!(*log.0.borrow(), vec!["press [4]"]);
        pump(&mut runner, 0.2, &log).unwrap(); // released, entering the delay
        assert_eq!(*log.0.borrow(), vec!["press [4]", "release"]);
        state.borrow_mut().frontmost = Some(target("other"));
        let result = pump(&mut runner, 0.5, &log);
        assert!(matches!(result, Err(RunError::ForegroundChanged)));
        assert_eq!(
            log.0
                .borrow()
                .iter()
                .filter(|l| l.starts_with("press"))
                .count(),
            1
        );
        // A late activation after cancelling no longer advances anything.
        runner
            .enqueue(2, HostAction::Application(editor.clone()))
            .unwrap();
        pump(&mut runner, 1.0, &log).unwrap();
        runner.cancel();
        assert_eq!(
            state.borrow().activations[1].state(),
            ActivationState::Cancelled
        );
        state.borrow().activations[1].complete(true);
        assert_eq!(
            state.borrow().activations[1].state(),
            ActivationState::Cancelled
        );
        pump(&mut runner, 2.0, &log).unwrap();
        assert!(!runner.is_busy());
    }

    #[test]
    fn queue_is_bounded_and_duplicate_control_does_not_accumulate() {
        let mut runner = ActionRunner::new(FakeLauncher::default());
        assert!(matches!(
            runner.enqueue(9, HostAction::Library("id".into())),
            Err(Error::MissingLibraryAction)
        ));
        for layer in [
            HostAction::MomentaryLayer(1),
            HostAction::ToggleLayer(1),
            HostAction::ToLayer(0),
            HostAction::OneShotLayer(1),
            HostAction::Scroll(crate::ScrollDelta { dx: 0, dy: 1 }),
        ] {
            assert!(matches!(runner.enqueue(9, layer), Err(Error::NotQueueable)));
        }
        for index in 0..8u8 {
            assert!(
                runner
                    .enqueue(index, HostAction::Application(target("x")))
                    .unwrap(),
                "{index}"
            );
        }
        assert!(!runner
            .enqueue(8, HostAction::Application(target("x")))
            .unwrap());
        assert!(!runner
            .enqueue(3, HostAction::Application(target("x")))
            .unwrap());
        runner.cancel();
        assert!(!runner.is_busy());
        assert!(runner
            .enqueue(3, HostAction::Application(target("x")))
            .unwrap());
    }
}
