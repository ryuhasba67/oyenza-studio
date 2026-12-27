// Adapted from PixelPerch, Copyright (c) 2026 Rover1218 (MIT).
//! A Win tap for Start and Win+1 to Win+9 in dock order (with Shift, a
//! new window). Windows' own taskbar keeps these keys even while hidden and
//! counts by its own order, so a low-level keyboard hook on its own thread
//! takes them first. Leave all other system shortcuts to Windows.

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
    VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_QUIT,
};

use crate::events::{WM_APP_DOCK_NUMBER, WM_APP_DOCK_START};

const START: u32 = 1;
const DIGITS: u32 = 2;
const CLIPS: u32 = 4;
const SWITCH: u32 = 8;

thread_local! {
    static WIN_V: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALT_TAB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TAB_DOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
static ENABLED: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct WinTap {
    held: u8,
    candidate: bool,
}
impl WinTap {
    fn event(&mut self, key: u32, up: bool, enabled: bool) -> bool {
        let bit = if key == VK_LWIN.0 as u32 {
            1
        } else if key == VK_RWIN.0 as u32 {
            2
        } else {
            self.candidate = false;
            return false;
        };
        if up {
            let tap = self.candidate && self.held == bit && enabled;
            self.held &= !bit;
            self.candidate = false;
            return tap;
        }
        if self.held & bit == 0 {
            self.candidate = self.held == 0 && enabled;
            self.held |= bit;
        }
        false
    }
}
thread_local! { static TAP: std::cell::RefCell<WinTap> = Default::default(); }

/// Which modifier keys are down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub win: bool,
    pub shift: bool,
    pub other: bool,
}

/// The app (counted from 0) `vk` asks for, if the dock takes it: 1 to 9
/// with Win, alone or with Shift.
pub fn number(vk: u32, m: Mods) -> Option<usize> {
    let digit = vk.checked_sub(u32::from(b'1')).filter(|d| *d < 9)?;
    (m.win && !m.other).then_some(digit as usize)
}

/// The window told about a press (`WM_APP_DOCK_NUMBER`).
static TARGET: AtomicIsize = AtomicIsize::new(0);
/// The digit taken and still held, whose repeats do nothing.
static HELD: AtomicU32 = AtomicU32::new(0);
/// A key Windows gives no meaning: pressed while Win is down, it keeps
/// Start from opening when Win is let go (the digit itself never arrives).
const VK_NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// The hook and its thread; dropping it gives the keys back to Windows.
pub struct NumberKeys {
    thread_id: u32,
    handle: Option<JoinHandle<()>>,
}

impl NumberKeys {
    pub fn start(target: HWND) -> Result<NumberKeys, String> {
        HELD.store(0, Ordering::Relaxed);
        TARGET.store(target.0 as isize, Ordering::Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("number-keys".into())
            .spawn(move || run(&tx))
            .map_err(|e| format!("number keys: {e}"))?;
        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(NumberKeys {
                thread_id,
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("number keys thread ended early".into()),
        }
    }

    pub fn configure(&self, start: bool, digits: bool, clips: bool, switch: bool) {
        ENABLED.store(u32::from(start) * START | u32::from(digits) * DIGITS
            | u32::from(clips) * CLIPS | u32::from(switch) * SWITCH, Ordering::Relaxed);
    }
}

impl Drop for NumberKeys {
    fn drop(&mut self) {
        ENABLED.store(0, Ordering::Relaxed);
        TARGET.store(0, Ordering::Relaxed);
        HELD.store(0, Ordering::Relaxed);
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run(ready: &Sender<Result<u32, String>>) {
    let mut msg = MSG::default();
    let id = unsafe {
        // Give the thread its message queue before anyone posts to it.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        GetCurrentThreadId()
    };
    let hook = unsafe { GetModuleHandleW(None).and_then(|m| SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), m, 0)) };
    let hook = match hook {
        Ok(h) => h,
        Err(e) => {
            let _ = ready.send(Err(format!("number keys hook: {e}")));
            return;
        }
    };
    let _ = ready.send(Ok(id));
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {}
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }
}

fn down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(vk.0)) < 0 }
}

fn mods() -> Mods {
    Mods {
        win: down(VK_LWIN) || down(VK_RWIN),
        shift: down(VK_SHIFT),
        other: down(VK_CONTROL) || down(VK_MENU),
    }
}

fn mask_start(release: Option<VIRTUAL_KEY>) -> bool {
    let key = |vk, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [
        key(VK_NOTHING, KEYBD_EVENT_FLAGS(0)),
        key(VK_NOTHING, KEYEVENTF_KEYUP),
        key(
            release.unwrap_or(VK_NOTHING),
            KEYEVENTF_KEYUP | windows::Win32::UI::Input::KeyboardAndMouse::KEYEVENTF_EXTENDEDKEY,
        ),
    ];
    let n = if release.is_some() { 3 } else { 2 };
    unsafe { SendInput(&keys[..n], size_of::<INPUT>() as i32) == n as u32 }
}

/// Pass the physical Win down through immediately so chords are unmodified.
/// Only replace a standalone release. Send the neutral key and release in
/// one batch so Explorer sees the mask before it sees Win up.
unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, lParam points to the key's KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if k.flags.0 & LLKHF_INJECTED.0 != 0 {
            return unsafe { CallNextHookEx(None, code, wp, lp) };
        }
        let enabled = ENABLED.load(Ordering::Relaxed);
        let up = k.flags.0 & LLKHF_UP.0 != 0;
        let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
        let eligible = win && enabled & START != 0 && (up || !(down(VK_CONTROL) || down(VK_MENU) || down(VK_SHIFT)));
        if TAP.with(|t| t.borrow_mut().event(k.vkCode, up, eligible)) {
            let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
            if !target.is_invalid() && mask_start(Some(VIRTUAL_KEY(k.vkCode as u16))) {
                unsafe {
                    let _ = PostMessageW(target, WM_APP_DOCK_START, WPARAM(0), LPARAM(0));
                }
                return LRESULT(1);
            }
        }
        let post = |msg, action| {
            let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
            !target.is_invalid() && unsafe { PostMessageW(target, msg, WPARAM(action), LPARAM(0)).is_ok() }
        };
        if k.vkCode == b'V' as u32 {
            if WIN_V.get() {
                if up { WIN_V.set(false); }
                return LRESULT(1);
            }
            if !up && enabled & CLIPS != 0 && mods() == (Mods { win: true, ..Default::default() })
                && post(crate::events::WM_APP_CLIPS, 0) {
                mask_start(None);
                WIN_V.set(true);
                return LRESULT(1);
            }
        }
        if k.vkCode == 0x09 {
            if up && TAB_DOWN.replace(false) { return LRESULT(1); }
            if !up && enabled & SWITCH != 0 && down(VK_MENU) && !down(VK_CONTROL)
                && !down(VK_LWIN) && !down(VK_RWIN)
                && post(crate::events::WM_APP_SWITCH, if down(VK_SHIFT) { 2 } else { 1 }) {
                if !ALT_TAB.replace(true) { mask_start(None); }
                TAB_DOWN.set(true);
                return LRESULT(1);
            }
        }
        if up && matches!(k.vkCode, 0x12 | 0xA4 | 0xA5) && ALT_TAB.replace(false) {
            post(crate::events::WM_APP_SWITCH, 0);
        }
        let digit = (u32::from(b'1')..=u32::from(b'9')).contains(&k.vkCode);
        if digit {
            let held = HELD.load(Ordering::Relaxed) == k.vkCode;
            if k.flags.0 & LLKHF_UP.0 != 0 {
                if held {
                    // Its press never arrived anywhere; nor does this.
                    HELD.store(0, Ordering::Relaxed);
                    return LRESULT(1);
                }
            } else if held {
                return LRESULT(1);
            } else if enabled & DIGITS != 0 {
                let m = mods();
                if let Some(n) = number(k.vkCode, m) {
                    HELD.store(k.vkCode, Ordering::Relaxed);
                    mask_start(None);
                    let target = HWND(TARGET.load(Ordering::Relaxed) as *mut _);
                    unsafe {
                        let _ = PostMessageW(target, WM_APP_DOCK_NUMBER, WPARAM(n), LPARAM(isize::from(m.shift)));
                    }
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

pub fn paste() {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_V;
    if mods() != Mods::default() || down(VK_V) { return; }
    let keys = [(VK_CONTROL, false), (VK_V, false), (VK_V, true), (VK_CONTROL, true)].map(|(key, up)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    });
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_win_only_once_on_release() {
        let mut tap = WinTap::default();
        for key in [VK_LWIN.0 as u32, VK_RWIN.0 as u32] {
            assert!(!tap.event(key, false, true));
            assert!(!tap.event(key, false, true));
            assert!(tap.event(key, true, true));
            assert!(!tap.event(key, true, true));
            for chord in [b'E' as u32, b'1' as u32, VK_SHIFT.0 as u32, 0x25] {
                tap.event(key, false, true);
                tap.event(chord, false, true);
                tap.event(chord, true, true);
                tap.event(key, false, true);
                assert!(!tap.event(key, true, true));
            }
            tap.event(key, false, false);
            assert!(!tap.event(key, true, true));
        }
    }

    #[test]
    fn only_win_and_a_digit_is_taken() {
        let win = Mods {
            win: true,
            ..Mods::default()
        };
        assert_eq!(number(u32::from(b'1'), win), Some(0));
        assert_eq!(number(u32::from(b'9'), win), Some(8));
        assert_eq!(number(u32::from(b'3'), Mods { shift: true, ..win }), Some(2));
        // Typing a digit, Win+0, Win+D and Win+Alt+1 are not ours.
        assert_eq!(number(u32::from(b'1'), Mods::default()), None);
        assert_eq!(number(u32::from(b'0'), win), None);
        assert_eq!(number(u32::from(b'D'), win), None);
        assert_eq!(number(u32::from(b'1'), Mods { other: true, ..win }), None);
    }
}
