//! Move a matching, already displayed Windows banner into history. The
//! listener cannot suppress delivery. Never open Win+N, change system settings,
//! remove a notification, or invoke an action supplied by the sender.
use super::{read, Seen, UserNotificationListener};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, Result, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsWindowVisible};

pub(crate) fn move_to_history(id: u32, seen: Seen) {
    crate::shell::run("notification banner", move || {
        let Ok(listener) = UserNotificationListener::Current() else { return };
        let _ = dismiss_matching(&seen, || {
            listener.GetNotification(id).and_then(|n| read(&n)).is_ok_and(|live| live == seen)
        });
    });
}

fn matches_banner(seen: &Seen, sender: &str, title: &str, body: &str) -> bool {
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut lines = seen.lines.iter().map(|s| words(s)).filter(|s| !s.is_empty());
    !sender.trim().is_empty() && sender.trim() == seen.app.trim()
        && lines.next().is_some_and(|s| s == words(title))
        && lines.collect::<Vec<_>>().join(" ") == words(body)
}

fn shell_host(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)); }
    let Some(path) = crate::services::sysmon::exe_path(pid) else { return false };
    let Some(root) = std::env::var_os("SystemRoot") else { return false };
    let host = std::path::PathBuf::from(root)
        .join(r"SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe");
    path.eq_ignore_ascii_case(&host.to_string_lossy())
}

fn find_button(a: &IUIAutomation, hwnd: HWND, seen: &Seen) -> Result<Option<IUIAutomationElement>> {
    unsafe {
        let by_id = |id: &str| a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id));
        let root = a.ElementFromHandle(hwnd)?;
        let pane = root.FindFirst(TreeScope_Descendants, &by_id("ToastCenterScrollViewer")?)?;
        let cards = pane.FindAll(TreeScope_Descendants, &by_id("NormalToastView")?)?;
        let mut found = None;
        for i in 0..cards.Length()? {
            let card = cards.GetElement(i)?;
            if card.CurrentClassName()?.to_string() != "FlexibleToastView" || card.CurrentIsOffscreen()?.as_bool() {
                continue;
            }
            let text = |id: &str| -> Result<String> {
                Ok(card.FindFirst(TreeScope_Descendants, &by_id(id)?)?.CurrentName()?.to_string())
            };
            let sender = text("SenderName")?;
            let title = text("Title")?;
            let body = text("MessageText").unwrap_or_default();
            if !matches_banner(seen, &sender, &title, &body) { continue; }
            if found.is_some() { return Ok(None); }
            let button = card.FindFirst(TreeScope_Descendants, &by_id("DismissButton")?)?;
            if button.CurrentControlType()? != UIA_ButtonControlTypeId { return Ok(None); }
            found = Some(button);
        }
        Ok(found)
    }
}

fn dismiss_matching(seen: &Seen, still_current: impl Fn() -> bool) -> Result<bool> {
    let a: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)? };
    if let Ok(client) = a.cast::<IUIAutomation2>() {
        unsafe {
            client.SetConnectionTimeout(250)?;
            client.SetTransactionTimeout(250)?;
        }
    }
    // The listener event can arrive before the shell builds its toast tree.
    // A bounded retry only for a freshly presented notice, no idle polling.
    let start = Instant::now();
    for delay in [0, 45, 110, 220, 420] {
        std::thread::sleep(Duration::from_millis(delay).saturating_sub(start.elapsed()));
        if start.elapsed() > Duration::from_millis(650) || !still_current() { break; }
        // EnumWindows omits the immersive shell windows on Windows 11.
        let mut last = HWND::default();
        for _ in 0..32 {
            let Ok(hwnd) = (unsafe { FindWindowExW(None, last, w!("Windows.UI.Core.CoreWindow"), None) }) else { break };
            last = hwnd;
            if !unsafe { IsWindowVisible(hwnd) }.as_bool() || !shell_host(hwnd) { continue; }
            let Ok(Some(button)) = find_button(&a, hwnd, seen) else { continue };
            unsafe {
                let action = button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?;
                if !still_current() || !IsWindowVisible(hwnd).as_bool() || !shell_host(hwnd) { return Ok(false); }
                action.Invoke()?;
                // Windows can acknowledge Invoke during the entrance animation
                // and leave the banner on screen. Retry only the very same
                // control, after that animation, never the next queued toast.
                std::thread::sleep(Duration::from_millis(320));
                if button.CurrentIsOffscreen().is_ok_and(|off| !off.as_bool())
                    && IsWindowVisible(hwnd).as_bool() && shell_host(hwnd) && still_current()
                {
                    if let Ok(Some(current)) = find_button(&a, hwnd, seen) {
                        if a.CompareElements(&button, &current)?.as_bool() {
                            action.Invoke()?;
                        }
                    }
                }
            }
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_same_sender_and_complete_message() {
        for app in ["Telegram", "Su Download Manager", "Windows PowerShell"] {
            let mut seen = Seen { app: app.into(), app_id: "Example".into(), created: 1,
                lines: vec!["Alice".into(), "Meet at".into(), "3".into()] };
            assert!(matches_banner(&seen, app, "Alice", "Meet at\n3"));
            assert!(!matches_banner(&seen, "Other", "Alice", "Meet at 3"));
            assert!(!matches_banner(&seen, app, "Alice", "Meet at 30"));
            assert!(!matches_banner(&seen, app, "Alice", ""));
            assert!(!matches_banner(&seen, app, "Bob", "Meet at 3"));
            seen.lines.truncate(1);
            assert!(matches_banner(&seen, app, "Alice", ""));
            seen.app.clear();
            assert!(!matches_banner(&seen, "", "Alice", ""));
        }
    }
}
