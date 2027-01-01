//! Windows 11 decides whether to show a corner banner before reporting
//! NotificationChanged. Set the sender's banner preference ahead of delivery.
//! Never disable notifications, sounds, or Notification Center history.
use poni_core::notifications::NotificationSettings;
use std::collections::HashSet;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

const ROOT: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings");
const BANNER: PCWSTR = w!("ShowBanner");
// Keep the undo record beside the preference. A crash between the two writes
// leaves enough information to restore on next start. No message data here.
const SAVED: PCWSTR = w!("OyenzaStudio.SavedShowBanner");
const INHERITED: u32 = 2;

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { let _ = RegCloseKey(self.0); }
    }
}

impl Key {
    fn open(parent: HKEY, path: PCWSTR, access: REG_SAM_FLAGS) -> Option<Self> {
        let mut key = HKEY::default();
        unsafe { RegOpenKeyExW(parent, path, 0, access, &mut key) }.ok().ok()?;
        Some(Self(key))
    }

    fn get(&self, name: PCWSTR) -> Result<Option<u32>, ()> {
        let mut value = 0u32;
        let mut len = 4;
        match unsafe { RegGetValueW(self.0, None, name, RRF_RT_REG_DWORD, None,
            Some((&mut value as *mut u32).cast()), Some(&mut len)) } {
            ERROR_SUCCESS if len == 4 => Ok(Some(value)),
            ERROR_FILE_NOT_FOUND => Ok(None),
            _ => Err(()),
        }
    }

    fn set(&self, name: PCWSTR, value: u32) -> bool {
        unsafe { RegSetValueExW(self.0, name, 0, REG_DWORD, Some(&value.to_le_bytes())) }.is_ok()
    }

    fn remove(&self, name: PCWSTR) -> bool {
        matches!(unsafe { RegDeleteValueW(self.0, name) }, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND)
    }

    fn has(&self, name: PCWSTR) -> bool {
        unsafe { RegQueryValueExW(self.0, name, None, None, None, None) }.is_ok()
    }

    fn suppress(&self) -> bool {
        if !matches!(self.get(w!("Enabled")), Ok(None | Some(1)))
            || !matches!(self.get(w!("ShowInActionCenter")), Ok(None | Some(1))) {
            self.restore();
            return false;
        }
        let Ok(current) = self.get(BANNER) else { return false };
        if current == Some(0) { return true; }
        if self.has(SAVED) {
            // Someone changed this setting in Windows. Leave their choice alone.
            self.restore();
            return false;
        }
        if !matches!(current, None | Some(1)) || !self.set(SAVED, current.unwrap_or(INHERITED)) {
            return false;
        }
        if !self.set(BANNER, 0) {
            self.remove(SAVED);
            return false;
        }
        true
    }

    fn restore(&self) {
        let Ok(Some(saved @ (1 | INHERITED))) = self.get(SAVED) else { return };
        if self.get(BANNER) == Ok(Some(0)) {
            let ok = if saved == INHERITED { self.remove(BANNER) } else { self.set(BANNER, saved) };
            if !ok { return; }
        }
        self.remove(SAVED);
    }
}

// The shell can use nested keys for known-folder IDs such as PowerShell.
// Enumerate existing sender keys only. Never create paths from toast data.
fn visit(key: &Key, prefix: &str, depth: usize, f: &mut impl FnMut(&str, &Key)) {
    if depth >= 32 { return; }
    for i in 0.. {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        let status = unsafe { RegEnumKeyExW(key.0, i, PWSTR(name.as_mut_ptr()), &mut len,
            None, PWSTR::null(), None, None) };
        if status != ERROR_SUCCESS { break; }
        let Some(sub) = Key::open(key.0, PCWSTR(name.as_ptr()), KEY_READ) else { continue };
        let Ok(name) = String::from_utf16(&name[..len as usize]) else { continue };
        let id = if prefix.is_empty() { name } else { format!(r"{prefix}\{name}") };
        if sub.has(w!("LastNotificationAddedTime")) || sub.has(SAVED) || sub.has(BANNER) {
            f(&id, &sub);
        }
        visit(&sub, &id, depth + 1, f);
    }
}

fn sender(root: &Key, id: &str) -> Option<Key> {
    if id.is_empty() || id.contains('\0') || id.split('\\').any(|s| matches!(s, "" | "." | "..")) {
        return None;
    }
    let path = HSTRING::from(id);
    Key::open(root.0, PCWSTR(path.as_ptr()), KEY_QUERY_VALUE | KEY_SET_VALUE)
}

pub(crate) fn recover() {
    let Some(root) = Key::open(HKEY_CURRENT_USER, ROOT, KEY_READ) else { return };
    visit(&root, "", 0, &mut |id, sub| {
        if sub.has(SAVED) {
            if let Some(key) = sender(&root, id) { key.restore(); }
        }
    });
}

#[derive(Default)]
pub(crate) struct Policy {
    active: bool,
    quiet: HashSet<String>,
}

impl Policy {
    pub(crate) fn sync(&mut self, settings: &NotificationSettings, available: bool, refresh: bool) {
        let active = available && settings.notch_only;
        if active == self.active && (!active || !refresh) { return; }
        self.active = active;
        self.quiet.clear();
        let Some(root) = Key::open(HKEY_CURRENT_USER, ROOT, KEY_READ) else { return };
        visit(&root, "", 0, &mut |id, sub| {
            let picked = settings.apps.iter().find(|a| a.id.eq_ignore_ascii_case(id));
            // New Windows senders are enabled by default, just as in remember().
            if active && picked.is_none_or(|a| a.on) {
                if sender(&root, id).is_some_and(|key| key.suppress()) {
                    self.quiet.insert(id.to_ascii_lowercase());
                }
            } else if sub.has(SAVED) {
                if let Some(key) = sender(&root, id) { key.restore(); }
            }
        });
    }

    /// A brand-new sender may not have had a Windows settings key at start.
    /// For its first delivery keep the existing exact-match fallback.
    pub(crate) fn needs_fallback(&mut self, id: &str) -> bool {
        if !self.active { return false; }
        let name = id.to_ascii_lowercase();
        if self.quiet.contains(&name) { return false; }
        if Key::open(HKEY_CURRENT_USER, ROOT, KEY_READ)
            .and_then(|root| sender(&root, id)).is_some_and(|key| key.suppress()) {
            self.quiet.insert(name);
        }
        true
    }
}

impl Drop for Policy {
    fn drop(&mut self) {
        if self.active { recover(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_round_trip_and_user_changes() {
        // A private volatile key, never a real app's notification preference.
        let path = HSTRING::from(format!(r"Software\OyenzaBannerTest_{}", std::process::id()));
        let mut raw = HKEY::default();
        let mut disposition = REG_CREATE_KEY_DISPOSITION::default();
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, &path, 0, None, REG_OPTION_VOLATILE,
                KEY_READ | KEY_SET_VALUE, None, &mut raw, Some(&mut disposition)).ok().unwrap();
        }
        let key = Key(raw);
        assert_eq!(disposition, REG_CREATED_NEW_KEY);
        struct Cleanup(HSTRING);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &self.0); }
            }
        }
        let _cleanup = Cleanup(path);
        assert!(key.suppress());
        assert_eq!(key.get(BANNER), Ok(Some(0)));
        assert_eq!(key.get(SAVED), Ok(Some(INHERITED)));
        assert!(key.suppress());
        key.restore();
        assert_eq!(key.get(BANNER), Ok(None));
        assert_eq!(key.get(SAVED), Ok(None));
        assert!(key.set(BANNER, 1));
        assert!(key.suppress());
        key.restore();
        assert_eq!(key.get(BANNER), Ok(Some(1)));
        assert!(key.set(BANNER, 0));
        assert!(key.suppress());
        assert!(!key.has(SAVED));
        key.restore();
        assert_eq!(key.get(BANNER), Ok(Some(0)));
        assert!(key.remove(BANNER));
        assert!(key.suppress());
        assert!(key.set(BANNER, 1));
        key.restore();
        assert_eq!(key.get(BANNER), Ok(Some(1)));
        for name in [w!("Enabled"), w!("ShowInActionCenter")] {
            assert!(key.set(name, 0));
            assert!(!key.suppress());
            assert!(!key.has(SAVED));
            assert_eq!(key.get(BANNER), Ok(Some(1)));
            assert_eq!(key.get(name), Ok(Some(0)));
            assert!(key.remove(name));
        }
    }
}
