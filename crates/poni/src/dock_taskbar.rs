//! Windows taskbar replacement. Record the original auto-hide setting before
//! changing Explorer, and use a sleeping watchdog to recover after a crash.
//! Adapted from PixelPerch's MIT-licensed taskbar recovery design.

use std::path::PathBuf;
use std::process::{Child, Command};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const GUARD_ARG: &str = "--restore-taskbar-after";

fn marker() -> PathBuf {
    crate::paths::cache_dir().join("dock-explorer-state.txt")
}

fn trays(class: PCWSTR) -> Vec<HWND> {
    let mut found = Vec::new();
    let mut previous = HWND::default();
    while let Ok(hwnd) = unsafe { FindWindowExW(None, previous, class, None) } {
        if hwnd.is_invalid() {
            break;
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid != std::process::id() {
            found.push(hwnd);
        }
        previous = hwnd;
    }
    found
}

pub fn main_tray() -> Option<HWND> {
    let mut shell = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell)); }
    trays(w!("Shell_TrayWnd")).into_iter().find(|&h| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
        pid != 0 && pid == shell
    })
}

fn all_trays() -> Vec<HWND> {
    let mut all = trays(w!("Shell_TrayWnd"));
    all.extend(trays(w!("Shell_SecondaryTrayWnd")));
    all
}

fn state(hwnd: HWND) -> usize {
    let mut data = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        ..Default::default()
    };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) }
}

fn set_state(hwnd: HWND, value: usize) {
    let mut data = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        lParam: LPARAM(value as isize),
        ..Default::default()
    };
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

fn hide() {
    for hwnd in all_trays() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn recover() {
    let Ok(text) = std::fs::read_to_string(marker()) else { return };
    let old = text.trim().parse::<usize>().unwrap_or_default();
    for hwnd in all_trays() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNA);
        }
    }
    if let Some(main) = main_tray() {
        set_state(main, old);
        let _ = std::fs::remove_file(marker());
    }
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    let name = String::from_utf16_lossy(&buf[..n]);
    if matches!(name.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub struct Guard {
    child: Child,
    hook: HWINEVENTHOOK,
}

impl Guard {
    pub fn start() -> std::result::Result<Self, String> {
        let main = main_tray().ok_or("Windows taskbar was not found")?;
        recover();
        let path = marker();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, state(main).to_string()).map_err(|e| e.to_string())?;
        let child =
            match std::env::current_exe().and_then(|exe| Command::new(exe).arg(GUARD_ARG).arg(std::process::id().to_string()).spawn()) {
                Ok(child) => child,
                Err(e) => {
                    let _ = std::fs::remove_file(path);
                    return Err(e.to_string());
                }
            };
        let mut guard = Self {
            child,
            hook: HWINEVENTHOOK::default(),
        };
        guard.rehook();
        if guard.hook.is_invalid() {
            return Err("Couldn't watch Explorer taskbar".into());
        }
        set_state(main, ABS_AUTOHIDE as usize);
        hide();
        Ok(guard)
    }

    /// Explorer can restart independently of the dock. Reattach its hook.
    pub fn rehook(&mut self) {
        unsafe {
            if !self.hook.is_invalid() {
                let _ = UnhookWinEvent(self.hook);
            }
            self.hook = HWINEVENTHOOK::default();
            if let Some(main) = main_tray() {
                let mut pid = 0;
                GetWindowThreadProcessId(main, Some(&mut pid));
                if pid != 0 {
                    self.hook = SetWinEventHook(
                        EVENT_OBJECT_SHOW,
                        EVENT_OBJECT_SHOW,
                        None,
                        Some(on_show),
                        pid,
                        0,
                        WINEVENT_OUTOFCONTEXT,
                    );
                }
            }
        }
    }

    pub fn explorer_restarted(&mut self) {
        self.rehook();
        if let Some(main) = main_tray() {
            set_state(main, ABS_AUTOHIDE as usize);
        }
        hide();
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            if !self.hook.is_invalid() {
                let _ = UnhookWinEvent(self.hook);
            }
        }
        recover();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// No timers or windows. Wait on the owning process handle and restore if
/// its normal cleanup did not remove the marker.
pub fn watchdog(pid: u32) {
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(handle, INFINITE);
            let _ = CloseHandle(handle);
        }
    }
    recover();
    // The normal exit path restores preferences itself. After a crash, avoid
    // leaving senders silent while the island is gone.
    if crate::autostart::packaged() {
        crate::services::notifications::policy::recover();
    }
}
