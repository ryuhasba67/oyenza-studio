//! Explorer taskbar pin import and event-driven synchronization.
//! Adapted from PixelPerch, Copyright (c) 2026 Rover1218 (MIT).
use std::thread::JoinHandle;
use windows::core::{w, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CLSIDFromString, CoTaskMemFree};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    IShellItem, IShellItem2, SHCreateItemFromIDList, SHCreateItemFromParsingName, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
};

const TASKBAND: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband");
const APPS_FOLDER: &str = "shell:AppsFolder\\";
const APPS_PARSING: &str = "::{4234D49B-0245-4DF3-B780-3893943456E1}\\";
const MAX_BYTES: usize = 2 * 1024 * 1024;

pub fn app_id(entry: &str) -> Option<&str> {
    let head = entry.get(..APPS_FOLDER.len())?;
    let id = entry.get(APPS_FOLDER.len()..)?;
    (head.eq_ignore_ascii_case(APPS_FOLDER) && !id.is_empty()).then_some(id)
}

fn parse_favorites(blob: &[u8]) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        match *blob.get(i)? {
            0xff => return Some(out),
            0 => {
                let len = u32::from_le_bytes(blob.get(i + 1..i + 5)?.try_into().ok()?) as usize;
                let end = (i + 5).checked_add(len)?;
                let item = blob.get(i + 5..end)?;
                if valid_pidl(item) {
                    out.push(item);
                } else {
                    return None;
                }
                i = end;
            }
            _ => return None,
        }
    }
}

fn valid_pidl(mut bytes: &[u8]) -> bool {
    while let Some(size) = bytes.get(..2) {
        let n = u16::from_le_bytes([size[0], size[1]]) as usize;
        if n == 0 {
            return true;
        }
        if n < 2 || n > bytes.len() {
            return false;
        }
        bytes = &bytes[n..];
    }
    // Explorer's serialized item lists sometimes omit the terminal zero.
    bytes.is_empty()
}

fn take_string(ptr: PWSTR) -> Option<String> {
    let text = unsafe { ptr.to_string() }.ok();
    unsafe {
        CoTaskMemFree(Some(ptr.0.cast()));
    }
    text.filter(|s| !s.is_empty())
}

pub fn known_folder(guid: &str) -> Option<String> {
    unsafe {
        let id = CLSIDFromString(&HSTRING::from(guid)).ok()?;
        take_string(SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).ok()?)
    }
}

pub fn program_of_app(id: &str) -> Option<String> {
    let target = PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
        pid: 2,
    };
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("{APPS_FOLDER}{id}")), None).ok()?;
        let path = take_string(item.GetString(&target).ok()?)?;
        if path.starts_with('{') {
            if let Some(end) = path.find('}') {
                if let Some(folder) = known_folder(&path[..=end]) {
                    return Some(format!("{folder}{}", &path[end + 1..]));
                }
            }
        }
        Some(path)
    }
}

pub fn display_name(entry: &str) -> Option<String> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(entry), None).ok()?;
        take_string(item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)
    }
}

// Portable applications can have an absolute path as their desktop AppID.
// Keep these as file targets, never pass them as AppsFolder command arguments.
pub(crate) fn desktop_target(id: &str) -> Option<String> {
    let path = std::path::Path::new(id);
    if path.is_absolute() && matches!(path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        && !id[2..].contains([':', '"']) && !id.chars().any(char::is_control)
        && !path.components().any(|c| c == std::path::Component::ParentDir)
        && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("lnk"))
    {
        return Some(id.to_owned());
    }
    crate::shell::app_id_ok(id).then(|| format!("{APPS_FOLDER}{id}"))
}

#[test]
fn portable_ids_remain_paths_and_packaged_ids_stay_in_apps_folder() {
    let exe = r"D:\Apps\Portable Tools\AVLUninstallerMaster.exe";
    assert_eq!(desktop_target(exe).as_deref(), Some(exe));
    assert_eq!(desktop_target("Tools!App").as_deref(), Some(r"shell:AppsFolder\Tools!App"));
    for bad in [r"D:\folder\..\other.exe", r"D:\foo.exe:ads.exe", r"\\server\share\a.exe", r"D:\setup.cmd", "https://example.org/a.exe"] {
        assert!(desktop_target(bad).is_none(), "{bad}");
    }
}

pub(crate) fn installed_apps() -> Option<Vec<crate::services::search::Entry>> {
    use crate::services::search::{Entry, Kind};
    use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems};
    let mut out = Vec::new();
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None) else { return None };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return None };
        loop {
            let mut batch = [None];
            let mut fetched = 0;
            items.Next(&mut batch, Some(&mut fetched)).ok()?;
            if fetched == 0 { break; }
            let item = batch[0].take()?;
            let Some(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take_string) else { continue };
            let Some(path) = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok().and_then(take_string) else { continue };
            let id = path.strip_prefix(APPS_PARSING).unwrap_or(&path);
            if let Some(target) = desktop_target(id) {
                out.push(Entry { name, target, kind: Kind::App });
            }
        }
    }
    Some(out)
}

fn entry(list: &[u8]) -> Option<String> {
    let mut buf = vec![0u16; list.len() / 2 + 2];
    unsafe {
        std::ptr::copy_nonoverlapping(list.as_ptr(), buf.as_mut_ptr().cast(), list.len());
    }
    let item: IShellItem = unsafe { SHCreateItemFromIDList(buf.as_ptr().cast::<ITEMIDLIST>()) }.ok()?;
    let name = take_string(unsafe { item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }.ok()?)?;
    if name
        .get(..APPS_PARSING.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(APPS_PARSING))
    {
        return Some(format!("{APPS_FOLDER}{}", &name[APPS_PARSING.len()..]));
    }
    let parent = unsafe { item.GetParent() }
        .ok()
        .and_then(|p| take_string(unsafe { p.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }.ok()?));
    if parent
        .as_deref()
        .is_some_and(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(APPS_PARSING.trim_end_matches('\\')))
    {
        return Some(format!("{APPS_FOLDER}{name}"));
    }
    Some(name)
}

/// None is an unreadable/incomplete registry value, so existing pins must not
/// be removed. Some(empty) is a successfully read, genuinely empty list.
pub fn import() -> Option<Vec<String>> {
    let mut len = 0u32;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            TASKBAND,
            w!("Favorites"),
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&mut len),
        ) != ERROR_SUCCESS
            || len as usize > MAX_BYTES
        {
            return None;
        }
        let mut blob = vec![0u8; len as usize];
        if RegGetValueW(
            HKEY_CURRENT_USER,
            TASKBAND,
            w!("Favorites"),
            RRF_RT_REG_BINARY,
            None,
            Some(blob.as_mut_ptr().cast()),
            Some(&mut len),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        blob.truncate(len as usize);
        let lists = parse_favorites(&blob)?;
        // An item that cannot be resolved is normally an uninstalled app;
        // preserve the others and retain their registry order.
        Some(lists.into_iter().filter_map(entry).collect())
    }
}

pub fn merge(dock: &[String], windows: &[String], seen: &[String]) -> Vec<String> {
    let has = |list: &[String], item: &str| list.iter().any(|p| p.eq_ignore_ascii_case(item));
    let mut result: Vec<_> = dock.iter().filter(|p| !has(seen, p) || has(windows, p)).cloned().collect();
    for item in windows {
        if !has(seen, item) && !has(&result, item) {
            result.push(item.clone());
        }
    }
    result
}

pub struct Watcher {
    stop: HANDLE,
    thread: Option<JoinHandle<()>>,
}
impl Watcher {
    pub fn start(sink: crate::events::EventSink) -> Option<Self> {
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let raw = stop.0 as isize;
        let thread = std::thread::Builder::new()
            .name("poni-dock-pins".into())
            .spawn(move || unsafe {
                let mut key = HKEY::default();
                if RegOpenKeyExW(HKEY_CURRENT_USER, TASKBAND, 0, KEY_NOTIFY, &mut key) != ERROR_SUCCESS {
                    return;
                }
                if let Ok(changed) = CreateEventW(None, false, false, None) {
                    loop {
                        if RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, changed, true) != ERROR_SUCCESS {
                            break;
                        }
                        let result = WaitForMultipleObjects(&[HANDLE(raw as *mut _), changed], false, INFINITE);
                        if result.0 != WAIT_OBJECT_0.0 + 1 {
                            break;
                        }
                        sink.send(crate::events::AppEvent::DockPinsChanged);
                    }
                    let _ = CloseHandle(changed);
                }
                let _ = RegCloseKey(key);
            })
            .ok();
        if thread.is_none() {
            unsafe {
                let _ = CloseHandle(stop);
            }
            return None;
        }
        Some(Self { stop, thread })
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(self.stop);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        unsafe {
            let _ = CloseHandle(self.stop);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_items_keep_order_and_reject_truncation() {
        let blob = [0, 4, 0, 0, 0, 2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0xff];
        assert_eq!(parse_favorites(&blob).unwrap().len(), 2);
        assert!(parse_favorites(&blob[..blob.len() - 1]).is_none());
    }
    #[test]
    fn synchronization_preserves_dock_order_and_local_unpins() {
        let v = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(merge(&v(&["B", "local"]), &v(&["A", "C"]), &v(&["A", "B"])), v(&["local", "C"]));
    }
}
