//! Software key repeat, for platforms that do not repeat synthesized keys themselves.
//!
//! Follows a physical keyboard: only the most recently pressed key repeats, pressing another key
//! takes over, and releasing the repeating key stops it. Modifiers and Caps Lock never repeat and
//! do not interrupt the key that does.

use std::time::{Duration, Instant};

use lackey_host::KeyEntry;

const FN: u8 = 0x01;
const CAPS_LOCK: u8 = 0x39;

/// How long a key is held before it repeats, and the time between repeats.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub delay: Duration,
    pub interval: Duration,
}

#[derive(Debug)]
struct Repeating {
    entry: KeyEntry,
    interval: Duration,
    next: Instant,
}

/// The key that is repeating, if any.
#[derive(Debug, Default)]
pub struct KeyRepeat(Option<Repeating>);

impl KeyRepeat {
    /// A key went down.
    pub fn pressed(&mut self, entry: KeyEntry, timing: Timing, now: Instant) {
        if entry.is_modifier() || matches!(entry.code, FN | CAPS_LOCK) {
            return;
        }
        self.0 = Some(Repeating {
            entry,
            interval: timing.interval,
            next: now + timing.delay,
        });
    }

    /// A key went up.
    pub fn released(&mut self, entry: KeyEntry) {
        if self.0.as_ref().is_some_and(|r| r.entry == entry) {
            self.0 = None;
        }
    }

    /// The key to repeat now. Returns at most one repeat per call, and repeats missed because of a
    /// late call are dropped, so a stall is never followed by a burst.
    pub fn due(&mut self, now: Instant) -> Option<KeyEntry> {
        let repeating = self.0.as_mut().filter(|r| r.next <= now)?;
        repeating.next += repeating.interval;
        if repeating.next <= now {
            repeating.next = now + repeating.interval;
        }
        Some(repeating.entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: KeyEntry = KeyEntry::new(0x04);
    const B: KeyEntry = KeyEntry::new(0x05);
    const SHIFT: KeyEntry = KeyEntry::new(0xE1);
    const TIMING: Timing = Timing {
        delay: Duration::from_millis(400),
        interval: Duration::from_millis(30),
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn repeats_after_the_delay_until_released() {
        let start = Instant::now();
        let mut repeat = KeyRepeat::default();
        repeat.pressed(A, TIMING, start);
        assert_eq!(repeat.due(start + ms(399)), None);
        assert_eq!(repeat.due(start + ms(400)), Some(A));
        assert_eq!(repeat.due(start + ms(429)), None);
        assert_eq!(repeat.due(start + ms(430)), Some(A));
        repeat.released(A);
        assert_eq!(repeat.due(start + ms(5000)), None);
    }

    #[test]
    fn keeps_the_average_rate_when_polled_every_20_ms() {
        let start = Instant::now();
        let mut repeat = KeyRepeat::default();
        repeat.pressed(A, TIMING, start);
        let count = (0..=50)
            .filter(|i| repeat.due(start + ms(400 + i * 20)).is_some())
            .count();
        // One second at 30 ms, plus the first repeat.
        assert_eq!(count, 34);
    }

    #[test]
    fn a_stall_is_not_followed_by_a_burst() {
        let start = Instant::now();
        let mut repeat = KeyRepeat::default();
        repeat.pressed(A, TIMING, start);
        assert_eq!(repeat.due(start + ms(2000)), Some(A));
        assert_eq!(repeat.due(start + ms(2001)), None);
        assert_eq!(repeat.due(start + ms(2030)), Some(A));
    }

    #[test]
    fn the_last_key_pressed_repeats_and_other_releases_do_not_stop_it() {
        let start = Instant::now();
        let mut repeat = KeyRepeat::default();
        repeat.pressed(A, TIMING, start);
        repeat.pressed(B, TIMING, start + ms(100));
        repeat.released(A);
        assert_eq!(repeat.due(start + ms(400)), None);
        assert_eq!(repeat.due(start + ms(500)), Some(B));
    }

    #[test]
    fn modifiers_neither_repeat_nor_interrupt() {
        let start = Instant::now();
        let mut repeat = KeyRepeat::default();
        for code in [0xE1, FN, CAPS_LOCK] {
            repeat.pressed(KeyEntry::new(code), TIMING, start);
        }
        assert_eq!(repeat.due(start + ms(400)), None);
        repeat.pressed(A, TIMING, start);
        repeat.pressed(SHIFT, TIMING, start + ms(100));
        repeat.released(SHIFT);
        assert_eq!(repeat.due(start + ms(400)), Some(A));
    }
}
