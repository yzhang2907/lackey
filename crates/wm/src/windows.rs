//! Windows: enumerates top-level windows, matches them by process executable, and activates with
//! `SetForegroundWindow`.
//!
//! Meaning of the `ApplicationTarget` fields: `bundle_identifier` = executable file name (without
//! `.exe`, case-insensitive), `path` = full path, `name` = display name. Only checked by compiling,
//! not verified on a real machine.

#![allow(unsafe_code)]

use std::path::Path;
use std::process::Command;
use std::time::Instant;

use lackey_host::{Activation, ApplicationTarget, Launcher};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows::core::BOOL;

/// Win32 launcher.
#[derive(Debug, Default)]
pub struct Win32Launcher {
    pending: Vec<(ApplicationTarget, Activation, Instant)>,
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the Vec<HWND> pointer we passed in, valid throughout the enumeration.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    // SAFETY: hwnd is the window EnumWindows is currently reporting; the call takes no pointers.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        list.push(hwnd);
    }
    BOOL(1)
}

fn exe_path(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: pid is a live local for the whole call, and an invalid hwnd only makes it fail.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    // SAFETY: takes no pointers; a pid that has gone away is reported as an error.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: handle was just opened with the access right this call needs. buffer and len are live
    // locals, and len holds the capacity of buffer, so the call cannot write past its end.
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    // SAFETY: handle is open, owned by this function, and not used after this.
    let _ = unsafe { CloseHandle(handle) };
    result.ok()?;
    Some(String::from_utf16_lossy(&buffer[..len as usize]))
}

fn matches(exe: &str, target: &ApplicationTarget) -> bool {
    if !target.path.is_empty() && exe.eq_ignore_ascii_case(&target.path) {
        return true;
    }
    let stem = Path::new(exe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let wanted = if target.bundle_identifier.is_empty() {
        &target.name
    } else {
        &target.bundle_identifier
    };
    !wanted.is_empty() && stem.eq_ignore_ascii_case(wanted.trim_end_matches(".exe"))
}

impl Win32Launcher {
    /// Create.
    pub fn new() -> Win32Launcher {
        Win32Launcher::default()
    }

    fn windows() -> Vec<HWND> {
        let mut list: Vec<HWND> = Vec::new();
        // SAFETY: the callback uses list only before EnumWindows returns.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut list as *mut Vec<HWND> as isize)) };
        list
    }

    fn find_window(target: &ApplicationTarget) -> Option<HWND> {
        Self::windows()
            .into_iter()
            .find(|hwnd| exe_path(*hwnd).is_some_and(|exe| matches(&exe, target)))
    }

    fn activate(hwnd: HWND) -> bool {
        // SAFETY: standard Win32 call.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd).as_bool()
        }
    }

    fn spawn(target: &ApplicationTarget) -> bool {
        if !target.path.is_empty() {
            return Command::new(&target.path).spawn().is_ok();
        }
        if !target.bundle_identifier.is_empty() {
            return Command::new("cmd")
                .args(["/C", "start", "", &target.bundle_identifier])
                .spawn()
                .is_ok();
        }
        false
    }
}

impl Launcher for Win32Launcher {
    fn launch(&mut self, target: &ApplicationTarget) -> Activation {
        let activation = Activation::pending();
        if let Some(hwnd) = Self::find_window(target) {
            activation.complete(Self::activate(hwnd));
            return activation;
        }
        if Self::spawn(target) {
            self.pending
                .push((target.clone(), activation.clone(), Instant::now()));
        } else {
            activation.complete(false);
        }
        activation
    }

    fn is_frontmost(&mut self, target: &ApplicationTarget) -> bool {
        // SAFETY: standard Win32 call.
        let hwnd = unsafe { GetForegroundWindow() };
        exe_path(hwnd).is_some_and(|exe| matches(&exe, target))
    }

    fn poll(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        for (target, activation, started) in pending {
            if activation.state() != lackey_host::ActivationState::Pending {
                continue;
            }
            if let Some(hwnd) = Self::find_window(&target) {
                activation.complete(Self::activate(hwnd));
            } else if started.elapsed().as_secs_f64() > lackey_host::runner::ACTIVATION_TIMEOUT {
                activation.complete(false);
            } else {
                self.pending.push((target, activation, started));
            }
        }
    }
}
