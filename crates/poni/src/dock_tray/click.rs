// Adapted from PixelPerch, Copyright (c) 2026 Rover1218 (MIT).
//! Clicks on a tray icon, sent to its app as Windows' taskbar sends them.

use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, GetWindowThreadProcessId, IsWindow, PostMessageW};

use super::host::Icon;
use super::wide_handle;

/// What the pointer did on an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClick {
    Left,
    Right,
    Double,
    Hover,
}

const WM_MOUSEMOVE: usize = 0x200;
const WM_LBUTTONDOWN: usize = 0x201;
const WM_LBUTTONUP: usize = 0x202;
const WM_LBUTTONDBLCLK: usize = 0x203;
const WM_RBUTTONDOWN: usize = 0x204;
const WM_RBUTTONUP: usize = 0x205;
const WM_CONTEXTMENU: usize = 0x7B;
const NIN_SELECT: usize = 0x400;
/// From this version on, icons also get `NIN_SELECT` and `WM_CONTEXTMENU`.
pub(super) const VERSION_3: u32 = 3;
/// Icons at this version get the pointer and their id with each message.
const VERSION_4: u32 = 4;

/// The (wParam, lParam) of each callback message for `click`, in order.
pub fn callback_messages(version: u32, click: TrayClick, uid: u32, x: i16, y: i16) -> Vec<(usize, isize)> {
    let v4 = version >= VERSION_4;
    let mut msgs = match click {
        TrayClick::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        TrayClick::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        TrayClick::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
        TrayClick::Hover => vec![WM_MOUSEMOVE],
    };
    if version < VERSION_3 {
        // Older icons get only the mouse messages.
        msgs.retain(|&m| m != NIN_SELECT && m != WM_CONTEXTMENU);
    }
    let point = (x as u16 as usize) | ((y as u16 as usize) << 16);
    msgs.into_iter()
        .map(|m| {
            if v4 {
                (point, (m | ((uid as u16 as usize) << 16)) as isize)
            } else {
                (uid as usize, m as isize)
            }
        })
        .collect()
}

/// Native menus can run on the callback thread or on a separate UI thread.
/// Some apps instead give focus to a custom borderless popup.
pub fn menu_active(owner: HWND, previous: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetGUIThreadInfo, GetWindowLongPtrW, GUITHREADINFO,
        GUI_INMENUMODE, GUI_POPUPMENUMODE, GWL_STYLE, WS_CAPTION, WS_POPUP, WS_VISIBLE,
    };
    unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(owner, Some(&mut pid));
        if thread == 0 { return false; }
        let in_menu = |tid| {
            let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            GetGUIThreadInfo(tid, &mut info).is_ok() && (info.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0
        };
        if in_menu(thread) { return true; }
        let fg = GetForegroundWindow();
        let mut fg_pid = 0;
        let fg_thread = GetWindowThreadProcessId(fg, Some(&mut fg_pid));
        if fg_pid != pid { return false; }
        let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
        (fg_thread != thread && in_menu(fg_thread))
            || (fg != previous && style & (WS_POPUP | WS_VISIBLE | WS_CAPTION).0 == (WS_POPUP | WS_VISIBLE).0)
    }
}

/// Sends `click` to the icon's app; false when its window is gone (the
/// icon should go too).
pub fn post_click(icon: &Icon, click: TrayClick, anchor: (i32, i32)) -> bool {
    let hwnd = HWND(wide_handle(icon.hwnd) as *mut _);
    if !unsafe { IsWindow(hwnd) }.as_bool() {
        return false;
    }
    if icon.callback == 0 {
        return true;
    }
    // The app may bring its own menu or window to the front.
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
    }
    for (wp, lp) in callback_messages(icon.version, click, icon.uid, anchor.0 as i16, anchor.1 as i16) {
        if let Err(e) = unsafe { PostMessageW(hwnd, icon.callback, WPARAM(wp), LPARAM(lp)) } {
            if e.code() == E_ACCESSDENIED {
                crate::pinfo!("tray click blocked (admin app)");
            }
            break;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_click_sends_down_up_select_to_version_4_icons() {
        assert_eq!(
            callback_messages(4, TrayClick::Left, 3, 10, 20),
            vec![
                (10 | (20 << 16), 0x201 | (3 << 16)),
                (10 | (20 << 16), 0x202 | (3 << 16)),
                (10 | (20 << 16), 0x400 | (3 << 16))
            ]
        );
    }

    #[test]
    fn old_icons_get_the_mouse_message_and_id() {
        assert_eq!(callback_messages(0, TrayClick::Left, 3, 10, 20), vec![(3, 0x201), (3, 0x202)]);
    }

    #[test]
    fn right_click_ends_with_contextmenu_for_version_4() {
        assert_eq!(callback_messages(4, TrayClick::Right, 1, 0, 0).last().unwrap().1 & 0xFFFF, 0x7B);
        assert_eq!(callback_messages(0, TrayClick::Right, 1, 0, 0), vec![(1, 0x204), (1, 0x205)]);
    }

    #[test]
    fn version_3_icons_get_the_extra_messages_in_the_old_form() {
        assert_eq!(
            callback_messages(3, TrayClick::Right, 5, 10, 20),
            vec![(5, 0x204), (5, 0x205), (5, 0x7B)]
        );
        assert_eq!(
            callback_messages(3, TrayClick::Left, 5, 10, 20),
            vec![(5, 0x201), (5, 0x202), (5, 0x400)]
        );
    }

    #[test]
    fn double_click_sequence() {
        assert_eq!(callback_messages(0, TrayClick::Double, 1, 0, 0), vec![(1, 0x203), (1, 0x202)]);
        assert_eq!(callback_messages(0, TrayClick::Hover, 1, 0, 0), vec![(1, 0x200)]);
    }

    #[test]
    fn a_pointer_left_of_the_main_screen_keeps_its_sign() {
        let (wp, _) = callback_messages(4, TrayClick::Hover, 1, -5, 7)[0];
        assert_eq!(((wp & 0xFFFF) as u16 as i16, (wp >> 16) as u16 as i16), (-5, 7));
    }
}
