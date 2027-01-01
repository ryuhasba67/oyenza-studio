//! Windows exposes no launch arguments on UserNotification. Invoke only the
//! primary ListViewItem in the system Notification Center. Never interpret
//! toast text as a path, command, URL or secondary action.
use super::{read, Seen, UserNotificationListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

pub(super) fn open(id: u32, seen: Seen) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    crate::shell::run("notification", move || {
        if BUSY.swap(true, Ordering::AcqRel) { return; }
        if !invoke(id, &seen).unwrap_or(false) {
            crate::shell::open_app(&seen.app_id);
        }
        BUSY.store(false, Ordering::Release);
    });
}

fn toggle() -> bool {
    if [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_N].into_iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0 as i32) } < 0) { return false; }
    let key = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
    };
    let keys = [key(VK_LWIN, KEYEVENTF_EXTENDEDKEY), key(VK_N, KEYBD_EVENT_FLAGS(0)),
        key(VK_N, KEYEVENTF_KEYUP), key(VK_LWIN, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32) == keys.len() as u32 }
}

fn shell_window() -> Option<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)); }
    let actual = crate::services::sysmon::exe_path(pid)?;
    let expected = std::path::PathBuf::from(std::env::var_os("SystemRoot")?)
        .join(r"SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe");
    actual.eq_ignore_ascii_case(&expected.to_string_lossy()).then_some(hwnd)
}

fn normalized(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn same_card(seen: &Seen, title: &str, body: &str, name: &str, stamp: &str) -> bool {
    let mut lines = seen.lines.iter().map(|s| normalized(s)).filter(|s| !s.is_empty());
    let Some(first) = lines.next() else { return false };
    let rest = lines.collect::<Vec<_>>().join(" ");
    if first != normalized(title) || rest != normalized(body) || seen.app.trim().is_empty() { return false; }
    // Narrator's name includes the sender after the message. A sender
    // mentioned in the message itself is not sufficient.
    let Some((_, suffix)) = name.rsplit_once(if body.is_empty() { title } else { body }) else { return false };
    let sender = suffix.trim_end().strip_suffix(stamp).unwrap_or(suffix).trim_end_matches([' ', ',', '，']);
    let Some(prefix) = sender.strip_suffix(seen.app.trim()) else { return false };
    prefix.trim().is_empty() || prefix.ends_with(". ") || prefix.ends_with(", ") || prefix.ends_with('，')
}

fn find_card(a: &IUIAutomation, hwnd: HWND, seen: &Seen) -> Result<Option<IUIAutomationElement>> {
    unsafe {
        let root = a.ElementFromHandle(hwnd)?;
        let by_id = |id: &str| a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id));
        let center = root.FindFirst(TreeScope_Descendants, &by_id("NotificationCenterGrid")?)?;
        let list = center.FindFirst(TreeScope_Descendants, &by_id("MainListView")?)?;
        let items = list.FindAll(TreeScope_Descendants,
            &a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ListItemControlTypeId.0))?)?;
        let mut candidate = None;
        for i in 0..items.Length()? {
            let item = items.GetElement(i)?;
            let name = item.CurrentName()?.to_string();
            if !name.contains(&seen.app) || item.CurrentClassName()?.to_string() != "ListViewItem" { continue; }
            let text = |id| -> Result<String> {
                Ok(item.FindFirst(TreeScope_Descendants, &by_id(id)?)?.CurrentName()?.to_string())
            };
            if same_card(seen, &text("Title")?, &text("Content").unwrap_or_default(), &name, &text("TimeStamp").unwrap_or_default()) {
                if candidate.is_some() { return Ok(None); }
                candidate = Some(item);
            }
        }
        Ok(candidate)
    }
}

fn invoke(id: u32, seen: &Seen) -> Result<bool> {
    let listener = UserNotificationListener::Current()?;
    if read(&listener.GetNotification(id)?)? != *seen { return Ok(false); }
    let a: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)? };
    if let Ok(a2) = a.cast::<IUIAutomation2>() {
        unsafe {
            a2.SetConnectionTimeout(400)?;
            a2.SetTransactionTimeout(400)?;
        }
    }
    let initial = shell_window();
    if initial.is_none() && !toggle() { return Ok(false); }
    // Only wait for the system flyout during a click. No idle watcher.
    let until = Instant::now() + Duration::from_millis(850);
    loop {
        if let Some(hwnd) = shell_window() {
            if let Ok(found) = find_card(&a, hwnd, seen) {
                if let Some(item) = found {
                    let live = read(&listener.GetNotification(id)?)?;
                    if live != *seen || shell_window() != Some(hwnd) { return Ok(false); }
                    unsafe {
                        let action = item.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?;
                        action.Invoke()?;
                    }
                    return Ok(true);
                }
                if Instant::now() >= until {
                    if initial.is_none() && shell_window() == Some(hwnd) { toggle(); }
                    return Ok(false);
                }
            }
        }
        if Instant::now() >= until { return Ok(false); }
        std::thread::sleep(Duration::from_millis(65));
    }
}

#[test]
fn only_match_sender_and_full_message() {
    let seen = Seen { created: 1, app_id: "Example!App".into(), app: "Example".into(),
        lines: vec!["Alice".into(), "Meet at 3".into()] };
    assert!(same_card(&seen, "Alice", "Meet at 3", "Alice, Meet at 3, Example, 10:00", "10:00"));
    assert!(same_card(&seen, "Alice", "Meet at 3", "Alice. Meet at 3. . Example 10:00", "10:00"));
    assert!(!same_card(&seen, "Alice", "Meet at 4", "Alice, Meet at 4, Example, 10:00", "10:00"));
    assert!(!same_card(&seen, "Alice", "Meet at 3", "Alice, Meet at 3, Other Example, 10:00", "10:00"));
}
