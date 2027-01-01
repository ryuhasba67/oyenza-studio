//! Shell notifications are scoped to the visible Start/Search surfaces.
//! Never read the PIDLs carried by the message. Rebuild from trusted roots.
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

pub const APPS_CHANGED: u32 = WM_APP + 43;
pub const FILES_CHANGED: u32 = WM_APP + 44;

pub struct Watch(Vec<u32>, Option<Directories>);

impl Watch {
    pub fn apps(hwnd: HWND) -> Self {
        let window = crate::events::SendHwnd::new(hwnd);
        let dirs = Directories::start(super::program_dirs(), move || unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(window.hwnd(), APPS_CHANGED, WPARAM(0), LPARAM(0));
        });
        let mut watch = if dirs.is_some() {
            Self::new(hwnd, APPS_CHANGED, &[FOLDERID_AppsFolder])
        } else {
            Self::new(hwnd, APPS_CHANGED, &[FOLDERID_Programs, FOLDERID_CommonPrograms, FOLDERID_AppsFolder])
        };
        watch.1 = dirs;
        watch
    }

    pub fn files(hwnd: HWND) -> Self {
        Self::new(hwnd, FILES_CHANGED, &[FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Desktop])
    }

    fn new(hwnd: HWND, message: u32, folders: &[windows::core::GUID]) -> Self {
        let mut cookies = Vec::new();
        for folder in folders {
            unsafe {
                let Ok(pidl) = SHGetKnownFolderIDList(folder, 0, None) else { continue };
                let entry = SHChangeNotifyEntry { pidl, fRecursive: true.into() };
                let cookie = SHChangeNotifyRegister(hwnd,
                    SHCNRF_ShellLevel | SHCNRF_InterruptLevel | SHCNRF_RecursiveInterrupt,
                    SHCNE_DISKEVENTS.0 as i32, message, 1, &entry);
                CoTaskMemFree(Some(pidl.cast()));
                if cookie != 0 { cookies.push(cookie); }
            }
        }
        Self(cookies, None)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        for cookie in &self.0 { unsafe { let _ = SHChangeNotifyDeregister(*cookie); } }
    }
}

// Shell recursion can miss the first shortcut while Explorer is starting
// its subscription. Arm both directory handles before the initial scan.
// One blocking wait only while Start or Search is visible, no polling.
struct Directories {
    stop: HANDLE,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct Change(HANDLE);
// The worker owns the handles and closes them on exit or spawn failure.
unsafe impl Send for Change {}
impl Drop for Change {
    fn drop(&mut self) { unsafe { let _ = FindCloseChangeNotification(self.0); } }
}

impl Directories {
    fn start(paths: impl Iterator<Item = std::path::PathBuf>, notify: impl Fn() + Send + 'static) -> Option<Self> {
        let changes: Vec<_> = paths.filter_map(|path| unsafe {
            FindFirstChangeNotificationW(&windows::core::HSTRING::from(path.as_os_str()), true,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE)
                .ok().map(Change)
        }).collect();
        if changes.is_empty() { return None; }
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let raw = stop.0 as isize;
        let thread = std::thread::Builder::new().name("poni-programs".into()).spawn(move || {
            let mut handles = vec![HANDLE(raw as *mut _)];
            handles.extend(changes.iter().map(|d| d.0));
            loop {
                let result = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                let i = result.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
                if i == 0 || i >= handles.len() { break; }
                if unsafe { FindNextChangeNotification(handles[i]) }.is_err() { break; }
                notify();
            }
        }).ok();
        if thread.is_none() { unsafe { let _ = CloseHandle(stop); } return None; }
        Some(Self { stop, thread })
    }
}

impl Drop for Directories {
    fn drop(&mut self) {
        unsafe { let _ = SetEvent(self.stop); }
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
        unsafe { let _ = CloseHandle(self.stop); }
    }
}

#[test]
fn immediate_nested_shortcut_create_and_delete() {
    let dir = std::env::temp_dir().join(format!("oyenza-watch-{}", std::process::id()));
    let sub = dir.join("Programs");
    std::fs::create_dir_all(&sub).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let watch = Directories::start(std::iter::once(dir.clone()), move || { let _ = tx.send(()); }).unwrap();
    let file = sub.join("sample.lnk");
    std::fs::write(&file, []).unwrap();
    let timeout = std::time::Duration::from_secs(2);
    rx.recv_timeout(timeout).unwrap();
    while rx.try_recv().is_ok() {}
    std::fs::remove_file(file).unwrap();
    rx.recv_timeout(timeout).unwrap();
    drop(watch);
    std::fs::remove_dir(sub).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
