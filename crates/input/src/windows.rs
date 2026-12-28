//! Windows: synthesizes keyboard and mouse events with `SendInput`. Needs no extra permission
//! (apart from UIPI restrictions).

#![allow(unsafe_code)]

use lackey_host::KeyEntry;
use lackey_proto::MouseCode;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_HWHEEL,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, SendInput, VIRTUAL_KEY,
};

use crate::hid_usage::windows_vk;
use crate::{Error, Injector, MouseButton, press_order};

/// Delta of one wheel notch.
const WHEEL_DELTA: i32 = 120;

/// SendInput injector.
#[derive(Debug, Default)]
pub struct SendInputInjector;

impl SendInputInjector {
    /// No initialization needed.
    pub fn open() -> Result<SendInputInjector, Error> {
        Ok(SendInputInjector)
    }

    fn send(inputs: &[INPUT]) -> Result<(), Error> {
        if inputs.is_empty() {
            return Ok(());
        }
        // SAFETY: inputs is a valid array of INPUT, and the length and cbSize match it.
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            return Err(Error::Io(std::io::Error::last_os_error()));
        }
        Ok(())
    }

    fn key_input(entry: KeyEntry, down: bool) -> Result<INPUT, Error> {
        let (vk, extended) = windows_vk(entry.code).ok_or(Error::UnmappedKey(entry.code))?;
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        Ok(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        })
    }

    fn mouse_input(flags: MOUSE_EVENT_FLAGS, data: u32, dx: i32, dy: i32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn button_input(button: MouseButton, down: bool) -> INPUT {
        let (flags, data) = match (button, down) {
            (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
            (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (MouseButton::Back, true) => (MOUSEEVENTF_XDOWN, 1),
            (MouseButton::Back, false) => (MOUSEEVENTF_XUP, 1),
            (MouseButton::Forward, true) => (MOUSEEVENTF_XDOWN, 2),
            (MouseButton::Forward, false) => (MOUSEEVENTF_XUP, 2),
        };
        Self::mouse_input(flags, data, 0, 0)
    }

    fn entries(entries: &[KeyEntry], down: bool) -> Result<Vec<INPUT>, Error> {
        let mut ordered = press_order(entries);
        if !down {
            ordered.reverse();
        }
        let mut inputs = Vec::new();
        for entry in ordered {
            match entry.mouse_code() {
                Some(MouseCode::Button(button)) => inputs.push(Self::button_input(button, down)),
                Some(MouseCode::WheelUp) if down => inputs.push(Self::mouse_input(
                    MOUSEEVENTF_WHEEL,
                    WHEEL_DELTA as u32,
                    0,
                    0,
                )),
                Some(MouseCode::WheelDown) if down => inputs.push(Self::mouse_input(
                    MOUSEEVENTF_WHEEL,
                    (-WHEEL_DELTA) as u32,
                    0,
                    0,
                )),
                Some(_) => {}
                None if entry.kind == 0x02 && entry.code != 0 => {
                    inputs.push(Self::key_input(entry, down)?)
                }
                None => {}
            }
        }
        Ok(inputs)
    }
}

impl Injector for SendInputInjector {
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        Self::send(&Self::entries(entries, true)?)
    }

    fn release(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        Self::send(&Self::entries(entries, false)?)
    }

    fn mouse_button(&mut self, button: MouseButton, down: bool) -> Result<(), Error> {
        Self::send(&[Self::button_input(button, down)])
    }

    fn wheel(&mut self, vertical: i32, horizontal: i32) -> Result<(), Error> {
        let mut inputs = Vec::new();
        if vertical != 0 {
            inputs.push(Self::mouse_input(
                MOUSEEVENTF_WHEEL,
                (vertical * WHEEL_DELTA) as u32,
                0,
                0,
            ));
        }
        if horizontal != 0 {
            inputs.push(Self::mouse_input(
                MOUSEEVENTF_HWHEEL,
                (horizontal * WHEEL_DELTA) as u32,
                0,
                0,
            ));
        }
        Self::send(&inputs)
    }

    fn pointer_move(&mut self, dx: i32, dy: i32) -> Result<(), Error> {
        Self::send(&[Self::mouse_input(MOUSEEVENTF_MOVE, 0, dx, dy)])
    }
}
