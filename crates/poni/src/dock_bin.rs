//! One shell subscription for all monitors. Querying a bin can touch
//! multiple disks, so coalesce changes and do that work off the UI thread.
use super::*;
use crate::events::{AppEvent, EventSink};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;

pub(crate) const CHANGED: u32 = WM_APP + 40;

pub(crate) struct Bin {
    cookie: u32,
    pub image: Option<Image>,
    pub full: Option<bool>,
    pending: bool,
    dirty: bool,
}

impl Bin {
    pub fn new(hwnd: HWND) -> Self {
        let cookie = unsafe {
            SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)
                .map(|pidl| {
                    let entry = SHChangeNotifyEntry {
                        pidl,
                        fRecursive: true.into(),
                    };
                    // The legacy delivery form is sufficient: no PIDL payload is read.
                    let id = SHChangeNotifyRegister(
                        hwnd,
                        SHCNRF_ShellLevel | SHCNRF_InterruptLevel,
                        SHCNE_ALLEVENTS.0 as i32,
                        CHANGED,
                        1,
                        &entry,
                    );
                    CoTaskMemFree(Some(pidl.cast()));
                    id
                })
                .unwrap_or(0)
        };
        if cookie == 0 {
            crate::pwarn!("Recycle Bin notifications unavailable, refreshing on right-click");
        }
        Self {
            cookie,
            image: None,
            full: None,
            pending: false,
            dirty: false,
        }
    }

    pub fn refresh(&mut self, sink: EventSink) {
        if self.pending {
            self.dirty = true;
            return;
        }
        self.dirty = false;
        self.pending = std::thread::Builder::new()
            .name("poni-bin".into())
            .spawn(move || {
                use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
                unsafe {
                    let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    let mut info = SHQUERYRBINFO {
                        cbSize: size_of::<SHQUERYRBINFO>() as u32,
                        ..Default::default()
                    };
                    let full = SHQueryRecycleBinW(PCWSTR::null(), &mut info).ok().map(|_| info.i64NumItems > 0);
                    if com.is_ok() {
                        CoUninitialize();
                    }
                    sink.send(AppEvent::BinState(full));
                }
            })
            .is_ok();
    }

    pub fn update(&mut self, full: Option<bool>, sink: EventSink) -> bool {
        self.pending = false;
        let changed = self.image.is_none() || (full.is_some() && full != self.full);
        if changed {
            self.full = full.or(self.full);
            self.image = stock_icon(self.full.unwrap_or(false));
        }
        if self.dirty {
            self.refresh(sink);
        }
        changed
    }
}
impl Drop for Bin {
    fn drop(&mut self) {
        if self.cookie != 0 {
            unsafe {
                let _ = SHChangeNotifyDeregister(self.cookie);
            }
        }
    }
}

pub(super) fn stock_icon(full: bool) -> Option<Image> {
    let mut info = SHSTOCKICONINFO {
        cbSize: size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        SHGetStockIconInfo(if full { SIID_RECYCLERFULL } else { SIID_RECYCLER }, SHGSI_ICON, &mut info).ok()?;
        let icon = info.hIcon;
        let image = image_from_icon(icon);
        let _ = DestroyIcon(icon);
        image
    }
}

pub(super) fn open() {
    let _ = std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn();
}

pub(crate) fn empty(target: crate::events::SendHwnd) {
    crate::shell::run("empty recycle bin", move || unsafe {
        // Keep Windows' own permanent-deletion prompt, progress and cancel.
        if let Err(e) = SHEmptyRecycleBinW(None, PCWSTR::null(), 0) {
            crate::pinfo!("Recycle Bin unchanged: {e}");
        }
        let _ = PostMessageW(target.hwnd(), CHANGED, WPARAM(0), LPARAM(0));
    });
}
