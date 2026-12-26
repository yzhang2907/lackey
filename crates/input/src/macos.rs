//! macOS: synthesizes keyboard and mouse events with CGEvent. Needs the "Accessibility" permission.
//!
//! While a modifier is held, events for subsequent ordinary keys must carry the corresponding
//! flags, otherwise the system does not treat them as a combo. Without the Accessibility permission
//! the system silently drops CGEvents, so [`CgEventInjector::open`] checks the permission first and
//! reports an error if it is missing, rather than pretending to succeed. The system's authorization
//! prompt appears only on the first check in the process; the runtime retries `open` later, so no
//! restart is needed after the user grants it.
//!
//! The system does not repeat synthesized keys, so held keys are repeated here with the delay and
//! rate from the user's keyboard settings.

// Only the FFI calls that check the permission and read the keyboard settings need unsafe.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField,
    ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;
use lackey_host::KeyEntry;
use lackey_i18n::tr;
use lackey_proto::MouseCode;

use crate::hid_usage::macos_keycode;
use crate::repeat::{KeyRepeat, Timing};
use crate::{press_order, Error, Injector, MouseButton};

/// CGEvent injector.
pub struct CgEventInjector {
    source: CGEventSource,
    held_flags: CGEventFlags,
    buttons: u8,
    repeat: KeyRepeat,
}

impl std::fmt::Debug for CgEventInjector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CgEventInjector")
    }
}

fn io_err(what: &str) -> Error {
    Error::Io(std::io::Error::other(what.to_string()))
}

fn modifier_flag(usage: u8) -> CGEventFlags {
    match usage {
        0xE0 | 0xE4 => CGEventFlags::CGEventFlagControl,
        0xE1 | 0xE5 => CGEventFlags::CGEventFlagShift,
        0xE2 | 0xE6 => CGEventFlags::CGEventFlagAlternate,
        0xE3 | 0xE7 => CGEventFlags::CGEventFlagCommand,
        0x01 => CGEventFlags::CGEventFlagSecondaryFn,
        _ => CGEventFlags::CGEventFlagNull,
    }
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
}

/// Whether the current process has the Accessibility permission; when `prompt` is true and it does
/// not, the system shows the authorization prompt.
pub fn accessibility_trusted(prompt: bool) -> bool {
    // SAFETY: kAXTrustedCheckOptionPrompt is a constant CFString exported by the framework;
    // wrapping it under the get rule does not transfer ownership.
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::from(prompt))]);
    // SAFETY: the dictionary passed in stays alive for the whole call.
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) }
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFPreferencesCurrentApplication: CFStringRef;
    fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
}

/// A whole-number user preference; global settings are included in the lookup.
fn preference(name: &'static str) -> Option<i64> {
    let key = CFString::from_static_string(name);
    // SAFETY: both arguments are valid CFStrings; the result is null or an object owned by the
    // caller, which `wrap_under_create_rule` releases.
    let value = unsafe {
        let value =
            CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), kCFPreferencesCurrentApplication);
        if value.is_null() {
            return None;
        }
        CFType::wrap_under_create_rule(value)
    };
    value.downcast::<CFNumber>()?.to_i64()
}

/// The user's key repeat settings. They are stored in 1/60 s; turning key repeat off stores a very
/// large number.
fn repeat_timing() -> Timing {
    let setting = |name, default| {
        let ticks = preference(name)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(default);
        Duration::from_secs(1) * ticks.max(1) / 60
    };
    // The defaults apply while the user has never changed the sliders.
    Timing {
        delay: setting("InitialKeyRepeat", 25),
        interval: setting("KeyRepeat", 6),
    }
}

impl CgEventInjector {
    /// Check the Accessibility permission and create the event source. Returns an error without the
    /// permission; the first check shows the system's authorization prompt.
    pub fn open() -> Result<CgEventInjector, Error> {
        static PROMPTED: AtomicBool = AtomicBool::new(false);
        let prompt = !PROMPTED.swap(true, Ordering::Relaxed);
        if !accessibility_trusted(prompt) {
            return Err(io_err(&tr!(
                "没有辅助功能权限。请打开「系统设置 → 隐私与安全性 → 辅助功能」，允许 Lackey（如果列表里的 Lackey 已经打开，比如刚更新过，请先用「−」删掉，再重新添加）。授权后等两三秒，再按一下键就能用，不用重启",
                "Lackey needs the Accessibility permission. Allow it under System Settings > Privacy & Security > Accessibility. If Lackey is already listed and on, for example right after an update, remove it with \"-\" and add it again. Then wait a few seconds and press a key; no restart is needed",
                "アクセシビリティの権限がありません。「システム設定」→「プライバシーとセキュリティ」→「アクセシビリティ」で Lackey を許可してください（アップデート直後など、Lackey がすでにオンになっている場合は、「−」で削除してから追加し直してください）。許可したら、数秒待ってからキーを押してください。再起動は不要です"
            )));
        }
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|()| {
            io_err(&tr!(
                "系统没能准备好发送按键",
                "Could not get ready to send keys",
                "キーを送信する準備ができませんでした"
            ))
        })?;
        Ok(CgEventInjector {
            source,
            held_flags: CGEventFlags::CGEventFlagNull,
            buttons: 0,
            repeat: KeyRepeat::default(),
        })
    }

    fn key(&mut self, entry: KeyEntry, down: bool) -> Result<(), Error> {
        let code = macos_keycode(entry.code).ok_or(Error::UnmappedKey(entry.code))?;
        let flag = modifier_flag(entry.code);
        if down {
            self.held_flags |= flag;
        } else {
            self.held_flags &= !flag;
            self.repeat.released(entry);
        }
        self.post_key(entry, code, down, false)?;
        if down {
            self.repeat.pressed(entry, repeat_timing(), Instant::now());
        }
        Ok(())
    }

    fn post_key(
        &self,
        entry: KeyEntry,
        code: u16,
        down: bool,
        is_repeat: bool,
    ) -> Result<(), Error> {
        let event = CGEvent::new_keyboard_event(self.source.clone(), code, down).map_err(|()| {
            io_err(&tr!(
                "系统没能生成按键操作",
                "Could not create a keyboard event",
                "キーボードイベントを作成できませんでした"
            ))
        })?;
        // F keys need the function flag; modifiers themselves are handled by the system with
        // flagsChanged semantics.
        let mut flags = self.held_flags;
        if matches!(entry.code, 0x3A..=0x45 | 0x68..=0x73) {
            flags |= CGEventFlags::CGEventFlagSecondaryFn;
        }
        event.set_flags(flags);
        if is_repeat {
            event.set_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT, 1);
        }
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn location(&self) -> Result<CGPoint, Error> {
        let probe = CGEvent::new(self.source.clone()).map_err(|()| {
            io_err(&tr!(
                "读不到指针的位置",
                "Could not read the pointer position",
                "ポインターの位置を取得できませんでした"
            ))
        })?;
        Ok(probe.location())
    }

    fn mouse(&mut self, button: MouseButton, down: bool) -> Result<(), Error> {
        let (kind, cg_button) = match (button, down) {
            (1, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
            (1, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
            (2, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
            (2, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
            (3..=5, true) => (CGEventType::OtherMouseDown, CGMouseButton::Center),
            (3..=5, false) => (CGEventType::OtherMouseUp, CGMouseButton::Center),
            _ => return Err(Error::UnmappedKey(button)),
        };
        let point = self.location()?;
        let event = CGEvent::new_mouse_event(self.source.clone(), kind, point, cg_button).map_err(
            |()| {
                io_err(&tr!(
                    "系统没能生成鼠标操作",
                    "Could not create a mouse event",
                    "マウスイベントを作成できませんでした"
                ))
            },
        )?;
        if button >= 3 {
            // Buttons 3–5 use OtherMouse, with the button number field starting at 2 (0 left, 1
            // right, 2 middle).
            event.set_integer_value_field(
                EventField::MOUSE_EVENT_BUTTON_NUMBER,
                i64::from(button) - 1,
            );
        }
        event.post(CGEventTapLocation::HID);
        if down {
            self.buttons |= 1 << (button - 1);
        } else {
            self.buttons &= !(1 << (button - 1));
        }
        Ok(())
    }
}

impl Injector for CgEventInjector {
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        for entry in press_order(entries) {
            match entry.mouse_code() {
                Some(MouseCode::Button(n)) => self.mouse(n, true)?,
                Some(MouseCode::WheelUp) => self.wheel(1, 0)?,
                Some(MouseCode::WheelDown) => self.wheel(-1, 0)?,
                None if entry.kind == 0x02 && entry.code != 0 => self.key(entry, true)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn release(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        for entry in press_order(entries).into_iter().rev() {
            match entry.mouse_code() {
                Some(MouseCode::Button(n)) => self.mouse(n, false)?,
                None if entry.kind == 0x02 && entry.code != 0 => self.key(entry, false)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn mouse_button(&mut self, button: MouseButton, down: bool) -> Result<(), Error> {
        self.mouse(button, down)
    }

    fn wheel(&mut self, vertical: i32, horizontal: i32) -> Result<(), Error> {
        let event = CGEvent::new_scroll_event(
            self.source.clone(),
            ScrollEventUnit::LINE,
            2,
            vertical,
            horizontal,
            0,
        )
        .map_err(|()| {
            io_err(&tr!(
                "系统没能生成滚动操作",
                "Could not create a scroll event",
                "スクロールイベントを作成できませんでした"
            ))
        })?;
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn pointer_move(&mut self, dx: i32, dy: i32) -> Result<(), Error> {
        let current = self.location()?;
        let point = CGPoint::new(current.x + f64::from(dx), current.y + f64::from(dy));
        let kind = if self.buttons & 1 != 0 {
            CGEventType::LeftMouseDragged
        } else {
            CGEventType::MouseMoved
        };
        let event = CGEvent::new_mouse_event(self.source.clone(), kind, point, CGMouseButton::Left)
            .map_err(|()| {
                io_err(&tr!(
                    "系统没能生成指针移动操作",
                    "Could not create a pointer-move event",
                    "ポインター移動イベントを作成できませんでした"
                ))
            })?;
        event.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn repeat(&mut self, now: Instant) -> Result<(), Error> {
        let Some(entry) = self.repeat.due(now) else {
            return Ok(());
        };
        let code = macos_keycode(entry.code).ok_or(Error::UnmappedKey(entry.code))?;
        self.post_key(entry, code, true, true)
            .inspect_err(|_| self.repeat = KeyRepeat::default())
    }
}
