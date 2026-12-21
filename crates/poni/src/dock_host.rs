//! Optional Windows dock. Windows shell events refresh the task list; painting
//! happens only for a changed list, pointer interaction or visible clock.

use crate::gfx::{Gfx, Image, ImageData, TextStyle, Weight};
use crate::icons::Icon;
use poni_core::geom::{Color, Rect};
use poni_core::settings::{
    DockAlign, DockApps, DockBattery, DockEdge, DockHide, DockOptions, DockQuick, DockSpeed, DockStartLogo, DockTray,
};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, WIN32_FIND_DATAW};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, GetKeyboardLayout, GetKeyboardLayoutList, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_LWIN,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, IShellLinkW, SHAppBarMessage, SHGetFileInfoW, ShellLink, ABE_BOTTOM,
    ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, HDROP, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("Studio.Dock");
const PAD: f32 = 8.0;
const GAP: f32 = 6.0;
const LABEL_ZONE: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Start,
    Search,
    Volume,
    Clock,
    App,
    Tray,
    TrayOverflow,
    Mic,
    Network,
    Battery,
    Quick,
    Language,
    Desktop,
}

struct Item {
    button: Button,
    name: String,
    path: String,
    exe: String,
    app_id: String,
    icon: Option<Image>,
    windows: Vec<HWND>,
    pinned: bool,
    tray: Option<crate::dock_tray::host::Icon>,
}

impl Item {
    fn button(button: Button, name: &str) -> Self {
        Self {
            button,
            name: name.into(),
            path: String::new(),
            exe: String::new(),
            app_id: String::new(),
            icon: None,
            windows: Vec::new(),
            pinned: false,
            tray: None,
        }
    }
}

fn launch(item: &Item) {
    if let Some(id) = crate::dock_pins::app_id(&item.path) {
        crate::shell::open_app(id);
    } else if !item.path.to_ascii_lowercase().ends_with(".lnk") && item.app_id.contains('!') {
        crate::shell::open_app(&item.app_id);
    } else {
        crate::shell::open(&item.path);
    }
}

pub enum Action {
    None,
    Search,
    Control,
    Today,
    Settings,
    Disable,
    Quit,
    Pins(Vec<String>),
    TrayOrder(Vec<String>),
    StatusOrder(Vec<String>),
    VolumeWheel(i32),
}

pub struct DockWindow {
    pub hwnd: HWND,
    pub shell_message: u32,
    pub shell_refresh_pending: bool,
    pub appbar_message: u32,
    reserved: Option<RECT>,
    appbar_registered: bool,
    gfx: Gfx,
    glass: Option<crate::dock_glass::Glass>,
    items: Vec<Item>,
    pins: Vec<String>,
    tray_shown: Vec<crate::dock_tray::host::Icon>,
    tray_more: Vec<crate::dock_tray::host::Icon>,
    tray_expanded: bool,
    options: DockOptions,
    edge: DockEdge,
    zoom_started: Option<f64>,
    zoom_progress: f32,
    work: RECT,
    monitor: crate::window::MonitorInfo,
    auto_hide: bool,
    tucked: bool,
    dpi: u32,
    at: (i32, i32),
    size: (f32, f32),
    tile: f32,
    active: HWND,
    hidden: bool,
    clock: String,
    accent: Color,
    date: String,
    language: String,
    volume: crate::state::VolumeState,
    power: crate::state::PowerState,
    badges: std::collections::HashMap<String, u32>,
    net_speed: String,
    pub hover: Option<usize>,
    pub tracking: bool,
    pub pressed: Option<usize>,
    pub preview: Option<crate::dock_preview::Preview>,
}

impl Drop for DockWindow {
    fn drop(&mut self) {
        unsafe {
            if self.appbar_registered {
                let mut data = self.appbar_data();
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            DragAcceptFiles(self.hwnd, false);
            let _ = DeregisterShellHookWindow(self.hwnd);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn register(wndproc: crate::window::WndProc) -> Result<()> {
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(windows::core::Error::from_win32());
        }
    }
    Ok(())
}

/// The shortcuts the person pinned to the Windows taskbar, by name.
pub fn pinned() -> Vec<(String, String)> {
    let Some(base) = std::env::var_os("APPDATA") else {
        return Vec::new();
    };
    let dir = std::path::Path::new(&base)
        .join("Microsoft")
        .join("Internet Explorer")
        .join("Quick Launch")
        .join("User Pinned")
        .join("TaskBar");
    let mut found: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p.to_string_lossy().into_owned())))
        .collect();
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
}

/// A file's icon as an image (premultiplied BGRA), or `None`.
fn icon_of(path: &str) -> Option<Image> {
    if crate::dock_pins::app_id(path).is_some() {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SHGetIDListFromObject, SHGFI_PIDL};
        unsafe {
            let shell: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            let pidl = SHGetIDListFromObject(&shell).ok()?;
            let mut info = SHFILEINFOW::default();
            let ok = SHGetFileInfoW(
                PCWSTR(pidl.cast()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut info),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON | SHGFI_PIDL,
            );
            CoTaskMemFree(Some(pidl.cast()));
            if ok == 0 || info.hIcon.is_invalid() {
                return None;
            }
            let image = image_from_icon(info.hIcon);
            let _ = DestroyIcon(info.hIcon);
            return image;
        }
    }
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: Plain shell and GDI calls on handles that are released below.
    unsafe {
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let image = image_from_icon(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

fn image_from_icon(handle: HICON) -> Option<Image> {
    unsafe {
        let mut icon = ICONINFO::default();
        let got = GetIconInfo(handle, &mut icon);
        let image = got.ok().and_then(|_| {
            let mut bmp = BITMAP::default();
            GetObjectW(
                icon.hbmColor,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut core::ffi::c_void),
            );
            let (w, h) = (bmp.bmWidth, bmp.bmHeight);
            if w <= 0 || h <= 0 {
                return None;
            }
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let lines = GetDIBits(
                dc,
                icon.hbmColor,
                0,
                h as u32,
                Some(px.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            if lines == 0 {
                return None;
            }
            // Old icons carry no alpha: take them as opaque. Then premultiply.
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
            for p in px.chunks_exact_mut(4) {
                let a = p[3] as u32;
                p[0] = (p[0] as u32 * a / 255) as u8;
                p[1] = (p[1] as u32 * a / 255) as u8;
                p[2] = (p[2] as u32 * a / 255) as u8;
            }
            Some(ImageData::new(w as u32, h as u32, px))
        });
        let _ = DeleteObject(icon.hbmColor);
        let _ = DeleteObject(icon.hbmMask);
        image
    }
}

/// Resolve pinned shortcuts to their executable for grouping. The original
/// shortcut is kept for launching so its arguments and working directory work.
pub fn target(path: &str) -> String {
    if let Some(id) = crate::dock_pins::app_id(path) {
        return crate::dock_pins::program_of_app(id).unwrap_or_default();
    }
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return path.to_owned();
    }
    unsafe {
        let result = (|| -> Result<String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(&HSTRING::from(path), STGM_READ)?;
            let mut buf = [0u16; 1024];
            let mut data = WIN32_FIND_DATAW::default();
            link.GetPath(&mut buf, &mut data, 0)?;
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            Ok(String::from_utf16_lossy(&buf[..end]))
        })();
        result.unwrap_or_default()
    }
}

fn name_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

const APP_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

fn window_app_id(window: HWND) -> String {
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    unsafe {
        SHGetPropertyStoreForWindow::<_, IPropertyStore>(window)
            .and_then(|store| store.GetValue(&APP_ID))
            .map(|value| value.to_string())
            .unwrap_or_default()
    }
}

pub fn shortcut_app_id(path: &str) -> String {
    if let Some(id) = crate::dock_pins::app_id(path) {
        return id.to_owned();
    }
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return String::new();
    }
    unsafe {
        let result = (|| -> Result<String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(&HSTRING::from(path), STGM_READ)?;
            let properties: IPropertyStore = link.cast()?;
            Ok(properties.GetValue(&APP_ID)?.to_string())
        })();
        result.unwrap_or_default()
    }
}

fn tasks() -> Vec<(HWND, String, String)> {
    unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lp.0 as *mut Vec<(HWND, String, String)>) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
                return BOOL(1);
            }
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
                return BOOL(1);
            }
            if style & WS_EX_APPWINDOW.0 == 0 && GetWindow(hwnd, GW_OWNER).is_ok_and(|h| !h.is_invalid()) {
                return BOOL(1);
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4).is_ok() && cloaked != 0 {
                return BOOL(1);
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() || pid == 0 {
                return BOOL(1);
            }
            if let Some(path) = crate::services::sysmon::exe_path(pid) {
                let app_id = window_app_id(hwnd);
                let path = if path.to_ascii_lowercase().ends_with("\\applicationframehost.exe") {
                    FindWindowExW(hwnd, None, w!("Windows.UI.Core.CoreWindow"), None)
                        .ok()
                        .and_then(|core| {
                            let mut pid = 0;
                            GetWindowThreadProcessId(core, Some(&mut pid));
                            crate::services::sysmon::exe_path(pid)
                        })
                        .unwrap_or(path)
                } else {
                    path
                };
                list.push((hwnd, path, app_id));
            }
        }
        BOOL(1)
    }
    let mut result = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut result as *mut _ as isize));
    }
    result
}

pub fn monitors(choice: poni_core::settings::DockMonitors, island: crate::window::MonitorInfo) -> Vec<crate::window::MonitorInfo> {
    use poni_core::settings::{DockMonitors, MonitorChoice};
    match choice {
        DockMonitors::Island => vec![island],
        DockMonitors::Primary => vec![crate::window::pick_monitor(MonitorChoice::Primary)],
        DockMonitors::All => {
            unsafe extern "system" fn visit(mon: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
                let list = unsafe { &mut *(lp.0 as *mut Vec<crate::window::MonitorInfo>) };
                if let Some(info) = crate::window::monitor_info(mon) {
                    list.push(info);
                }
                BOOL(1)
            }
            let mut list = Vec::new();
            unsafe {
                let _ = EnumDisplayMonitors(None, None, Some(visit), LPARAM(&mut list as *mut _ as isize));
            }
            if list.is_empty() {
                list.push(island);
            }
            list
        }
    }
}

impl DockWindow {
    pub fn new(monitor: crate::window::MonitorInfo, replace: bool, options: &DockOptions) -> Result<Self> {
        let work = if replace { monitor.rect } else { monitor.work };
        let edge = if options.edge == DockEdge::Auto {
            let mut data = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                ..Default::default()
            };
            if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut data) } != 0 {
                match data.uEdge {
                    ABE_TOP => DockEdge::Top,
                    ABE_LEFT => DockEdge::Left,
                    ABE_RIGHT => DockEdge::Right,
                    _ => DockEdge::Bottom,
                }
            } else {
                DockEdge::Bottom
            }
        } else {
            options.edge
        };
        let dpi = monitor.dpi;
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Oyenza Studio Dock"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                GetModuleHandleW(None)?,
                None,
            )?
        };
        let gfx = match Gfx::new(dpi as f32, hwnd) {
            Ok(g) => g.software_only(),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };
        let shell_message = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
        let appbar_message = unsafe { RegisterWindowMessageW(w!("Studio.Dock.AppBar")) };
        unsafe {
            DragAcceptFiles(hwnd, true);
        }
        if !unsafe { RegisterShellHookWindow(hwnd) }.as_bool() {
            crate::pwarn!("dock: shell events not registered");
        }
        let pins = options
            .pins
            .clone()
            .unwrap_or_else(|| pinned().into_iter().map(|(_, path)| path).collect());
        let mut dock = Self {
            hwnd,
            shell_message,
            shell_refresh_pending: false,
            appbar_message,
            reserved: None,
            appbar_registered: false,
            gfx,
            glass: if options.glass_blur {
                crate::dock_glass::Glass::new().ok()
            } else {
                None
            },
            items: Vec::new(),
            pins,
            tray_shown: Vec::new(),
            tray_more: Vec::new(),
            tray_expanded: false,
            options: options.clone(),
            edge,
            zoom_started: None,
            zoom_progress: 1.0,
            work,
            monitor,
            auto_hide: false,
            tucked: false,
            dpi,
            at: (0, 0),
            size: (1.0, 1.0),
            tile: 48.0,
            active: HWND::default(),
            hidden: false,
            clock: String::new(),
            accent: Color::hex(0xF4A7BC),
            date: String::new(),
            language: String::new(),
            volume: Default::default(),
            power: Default::default(),
            badges: Default::default(),
            net_speed: String::new(),
            hover: None,
            tracking: false,
            pressed: None,
            preview: None,
        };
        if replace && options.reserve_space && options.hide == DockHide::Never {
            let mut data = dock.appbar_data();
            dock.appbar_registered = unsafe { SHAppBarMessage(ABM_NEW, &mut data) } != 0;
        }
        dock.refresh();
        Ok(dock)
    }

    pub fn matches(&self, options: &DockOptions) -> bool {
        &self.options == options
    }

    pub fn monitor(&self) -> crate::window::MonitorInfo {
        self.monitor
    }

    pub fn update_policy(&mut self, away: bool, island_fullscreen: bool) {
        let fg = unsafe { GetForegroundWindow() };
        let here = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTONULL) }.0 as isize == self.monitor.handle;
        let maximized = here && unsafe { IsZoomed(fg).as_bool() };
        let mut bounds = RECT::default();
        let fullscreen = here && unsafe { GetWindowRect(fg, &mut bounds) }.is_ok() && bounds == self.monitor.rect;
        self.set_hidden(away || (self.options.hide_fullscreen && (fullscreen || island_fullscreen)));
        let auto = match self.options.hide {
            DockHide::Never => false,
            DockHide::Always => true,
            DockHide::Maximized => maximized,
        };
        if auto != self.auto_hide {
            self.auto_hide = auto;
            self.tucked = auto;
            self.paint();
        }
    }

    pub fn reveal(&mut self) -> bool {
        if !self.tucked {
            return false;
        }
        self.tucked = false;
        self.paint();
        true
    }

    pub fn pointer_left(&mut self) {
        if self.auto_hide && !self.tucked {
            self.tucked = true;
            self.hover = None;
            self.paint();
        }
    }

    fn vertical(&self) -> bool {
        matches!(self.edge, DockEdge::Left | DockEdge::Right)
    }
    fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    pub fn refresh(&mut self) {
        self.preview = None;
        let mut old = std::mem::take(&mut self.items);
        let old_order: Vec<_> = old
            .iter()
            .filter(|i| i.button == Button::App && !i.pinned)
            .map(|i| (i.exe.clone(), i.app_id.clone()))
            .collect();
        let mut apps = Vec::new();
        for path in &self.pins {
            let mut item = if let Some(i) = old
                .iter()
                .position(|i| i.button == Button::App && i.path.eq_ignore_ascii_case(path))
            {
                old.swap_remove(i)
            } else {
                Item {
                    button: Button::App,
                    name: crate::dock_pins::display_name(path).unwrap_or_else(|| name_of(path)),
                    path: path.clone(),
                    exe: target(path),
                    app_id: shortcut_app_id(path),
                    icon: icon_of(path),
                    windows: Vec::new(),
                    pinned: true,
                    tray: None,
                }
            };
            item.pinned = true;
            item.windows.clear();
            apps.push(item);
        }
        for (hwnd, path, app_id) in tasks() {
            if self.options.monitor_apps && unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }.0 as isize != self.monitor.handle {
                continue;
            }
            if let Some(item) = apps.iter_mut().find(|i| {
                (!app_id.is_empty() && i.app_id.eq_ignore_ascii_case(&app_id)) || (i.app_id.is_empty() && i.exe.eq_ignore_ascii_case(&path))
            }) {
                if item.app_id.is_empty() {
                    item.app_id = app_id.clone();
                }
                item.windows.push(hwnd);
            } else {
                let mut item = if let Some(i) = old.iter().position(|i| {
                    i.button == Button::App
                        && ((!app_id.is_empty() && i.app_id.eq_ignore_ascii_case(&app_id))
                            || (i.app_id.is_empty() && i.exe.eq_ignore_ascii_case(&path)))
                }) {
                    old.swap_remove(i)
                } else {
                    Item {
                        button: Button::App,
                        name: name_of(&path),
                        path: path.clone(),
                        exe: path.clone(),
                        app_id: app_id.clone(),
                        icon: icon_of(&path),
                        windows: Vec::new(),
                        pinned: false,
                        tray: None,
                    }
                };
                item.windows = vec![hwnd];
                item.pinned = false;
                apps.push(item);
            }
        }
        // Preserve the order of already-running apps even when their z-order changes.
        let pinned_count = apps.iter().take_while(|i| i.pinned).count();
        apps[pinned_count..].sort_by_key(|item| {
            old_order
                .iter()
                .position(|(exe, id)| exe == &item.exe && id == &item.app_id)
                .unwrap_or(usize::MAX)
        });
        apps.retain(|i| match self.options.apps {
            DockApps::All => true,
            DockApps::Pinned => i.pinned,
            DockApps::Running => !i.windows.is_empty(),
        });
        let mut items = Vec::new();
        if self.options.start {
            items.push(Item::button(Button::Start, "Start"));
        }
        if self.options.search {
            items.push(Item::button(Button::Search, "Search"));
        }
        items.extend(apps);
        let mut status = Vec::new();
        if self.options.mic {
            status.push(Item::button(Button::Mic, "Microphone"));
        }
        if self.options.network {
            status.push(Item::button(Button::Network, "Network"));
        }
        if self.options.sound {
            status.push(Item::button(Button::Volume, "Volume"));
        }
        if self.power.has_battery {
            status.push(Item::button(Button::Battery, "Battery"));
        }
        if self.options.quick == DockQuick::Always || (self.options.quick == DockQuick::Auto && !self.power.has_battery) {
            status.push(Item::button(Button::Quick, "Quick settings"));
        }
        if self.options.language && unsafe { GetKeyboardLayoutList(None) } > 1 {
            status.push(Item::button(Button::Language, "Keyboard language"));
        }
        status.sort_by_key(|i| {
            self.options
                .status_order
                .iter()
                .position(|name| name == &i.name)
                .unwrap_or(usize::MAX)
        });
        items.extend(status);
        if !self.tray_more.is_empty() {
            items.push(Item::button(Button::TrayOverflow, "Hidden tray icons"));
        }
        for icon in self
            .tray_shown
            .iter()
            .chain(if self.tray_expanded { self.tray_more.iter() } else { [].iter() })
        {
            let cached = old
                .iter()
                .find(|item| {
                    item.tray
                        .as_ref()
                        .is_some_and(|t| t.id == icon.id && t.icon.as_ref().map(|i| i.handle()) == icon.icon.as_ref().map(|i| i.handle()))
                })
                .and_then(|item| item.icon.clone());
            let image = cached.or_else(|| icon.icon.as_ref().and_then(|i| image_from_icon(i.handle())));
            items.push(Item {
                button: Button::Tray,
                name: if icon.tip.is_empty() {
                    name_of(&icon.exe)
                } else {
                    icon.tip.clone()
                },
                path: String::new(),
                exe: String::new(),
                app_id: String::new(),
                icon: image,
                windows: Vec::new(),
                pinned: false,
                tray: Some(icon.clone()),
            });
        }
        if self.options.clock {
            items.push(Item::button(Button::Clock, "Date and time"));
        }
        if self.options.desktop {
            items.push(Item::button(Button::Desktop, "Show desktop"));
        }
        self.items = items;
        self.active = unsafe { GetForegroundWindow() };
        self.update_language();
        self.hover = None;
        self.pressed = None;
        self.layout();
        self.update_clock();
        self.paint();
    }

    fn appbar_data(&self) -> APPBARDATA {
        let edge = match self.edge {
            DockEdge::Auto | DockEdge::Bottom => ABE_BOTTOM,
            DockEdge::Top => ABE_TOP,
            DockEdge::Left => ABE_LEFT,
            DockEdge::Right => ABE_RIGHT,
        };
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uCallbackMessage: self.appbar_message,
            uEdge: edge,
            rc: self.work,
            ..Default::default()
        }
    }

    fn reserve(&mut self, thickness: i32) -> Option<RECT> {
        if !self.appbar_registered {
            return None;
        }
        let mut data = self.appbar_data();
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
        }
        match self.edge {
            DockEdge::Top => data.rc.bottom = data.rc.top + thickness,
            DockEdge::Auto | DockEdge::Bottom => data.rc.top = data.rc.bottom - thickness,
            DockEdge::Left => data.rc.right = data.rc.left + thickness,
            DockEdge::Right => data.rc.left = data.rc.right - thickness,
        }
        if self.reserved != Some(data.rc) {
            unsafe {
                SHAppBarMessage(ABM_SETPOS, &mut data);
            }
            self.reserved = Some(data.rc);
        }
        self.reserved
    }

    pub fn appbar_changed(&mut self) {
        self.layout();
        self.paint();
    }

    pub fn drop_files(&mut self, drop: HDROP) -> Action {
        let (point, files) = unsafe {
            let mut point = POINT::default();
            let _ = DragQueryPoint(drop, &mut point);
            let count = DragQueryFileW(drop, u32::MAX, None);
            let mut files = Vec::new();
            for index in 0..count {
                let len = DragQueryFileW(drop, index, None);
                let mut buf = vec![0; len as usize + 1];
                let n = DragQueryFileW(drop, index, Some(&mut buf)) as usize;
                files.push(String::from_utf16_lossy(&buf[..n]));
            }
            DragFinish(drop);
            (point, files)
        };
        if let Some(item) = self
            .item_at(point.x, point.y)
            .and_then(|i| self.items.get(i))
            .filter(|i| i.button == Button::App && !i.exe.is_empty())
        {
            let _ = std::process::Command::new(&item.exe).args(&files).spawn();
            return Action::None;
        }
        let mut changed = false;
        for file in files {
            if std::path::Path::new(&file)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("exe"))
                && !self.pins.iter().any(|p| p.eq_ignore_ascii_case(&file))
            {
                self.pins.push(file);
                changed = true;
            }
        }
        if changed {
            Action::Pins(self.pins.clone())
        } else {
            Action::None
        }
    }

    fn layout(&mut self) {
        let s = self.scale();
        let vertical = self.vertical();
        let length = if vertical {
            self.work.bottom - self.work.top
        } else {
            self.work.right - self.work.left
        } as f32
            / s;
        let count = self.items.len().max(1) as f32;
        let edge_gap = if self.options.floating {
            self.options.gap.min(24) as f32
        } else {
            0.0
        };
        let available = (length - 2.0 * (edge_gap + PAD)).max(1.0);
        self.tile = (self.options.size.clamp(32, 72) as f32).min(((available + GAP) / count - GAP).max(1.0));
        let content = count * self.tile + (count - 1.0) * GAP + 2.0 * PAD;
        let long = if self.options.full_width {
            length - 2.0 * edge_gap
        } else {
            content.min(length - 2.0 * edge_gap)
        };
        let short = self.tile + 2.0 * PAD;
        self.size = if vertical {
            (short + LABEL_ZONE, long)
        } else {
            (long, short + LABEL_ZONE)
        };
        let w = (self.size.0 * s).ceil() as i32;
        let h = (self.size.1 * s).ceil() as i32;
        let gap = (edge_gap * s).round() as i32;
        let cx = self.work.left + (self.work.right - self.work.left - w) / 2;
        let cy = if vertical && self.options.vertical_align == DockAlign::Start {
            self.work.top + gap
        } else {
            self.work.top + (self.work.bottom - self.work.top - h) / 2
        };
        let reserved = self.reserve(((short + edge_gap) * s).ceil() as i32);
        let work = reserved.unwrap_or(self.work);
        self.at = match self.edge {
            DockEdge::Auto | DockEdge::Bottom => (cx, work.bottom - h - gap),
            DockEdge::Top => (cx, work.top + gap),
            DockEdge::Left => (work.left + gap, cy),
            DockEdge::Right => (work.right - w - gap, cy),
        };
    }

    fn card(&self) -> Rect {
        match self.edge {
            DockEdge::Auto | DockEdge::Bottom => Rect::new(0.0, LABEL_ZONE, self.size.0, self.size.1 - LABEL_ZONE),
            DockEdge::Top => Rect::new(0.0, 0.0, self.size.0, self.size.1 - LABEL_ZONE),
            DockEdge::Left => Rect::new(0.0, 0.0, self.size.0 - LABEL_ZONE, self.size.1),
            DockEdge::Right => Rect::new(LABEL_ZONE, 0.0, self.size.0 - LABEL_ZONE, self.size.1),
        }
    }

    fn tile(&self, i: usize) -> Rect {
        let card = self.card();
        let count = self.items.len().max(1) as f32;
        let total = count * self.tile + (count - 1.0) * GAP;
        let offset = i as f32 * (self.tile + GAP) - total / 2.0;
        let c = card.center();
        if self.vertical() {
            Rect::new(
                c.x - self.tile / 2.0,
                if self.options.vertical_align == DockAlign::Start {
                    card.y + PAD + i as f32 * (self.tile + GAP)
                } else {
                    c.y + offset
                },
                self.tile,
                self.tile,
            )
        } else {
            Rect::new(c.x + offset, c.y - self.tile / 2.0, self.tile, self.tile)
        }
    }

    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let p = poni_core::geom::Point::new(x as f32 / self.scale(), y as f32 / self.scale());
        (0..self.items.len()).find(|&i| self.tile(i).contains(p))
    }

    pub fn hover_changed(&mut self, hover: Option<usize>, animate: bool) -> bool {
        self.hover = hover;
        self.zoom_progress = if animate && self.options.zoom && hover.is_some() {
            0.0
        } else {
            1.0
        };
        self.zoom_started = (self.zoom_progress < 1.0).then(crate::clock::mono);
        self.paint();
        self.zoom_started.is_some()
    }

    pub fn animate_hover(&mut self, watched: bool) -> bool {
        let Some(start) = self.zoom_started else { return false };
        let duration = match self.options.speed {
            DockSpeed::Slow => 0.25,
            DockSpeed::Normal => 0.14,
            DockSpeed::Fast => 0.07,
        };
        let t = if watched {
            ((crate::clock::mono() - start) / duration).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        self.zoom_progress = 1.0 - (1.0 - t).powi(3);
        if t >= 1.0 {
            self.zoom_started = None;
        }
        self.paint();
        self.zoom_started.is_some()
    }

    pub fn show_preview(&mut self) {
        if !self.options.previews || self.hidden || self.tucked || self.pressed.is_some() {
            return;
        }
        let Some(i) = self.hover else { return };
        let Some(item) = self.items.get(i) else { return };
        if item.windows.is_empty() {
            return;
        }
        let s = self.scale();
        let t = self.tile(i);
        let anchor = RECT {
            left: self.at.0 + (t.x * s) as i32,
            top: self.at.1 + (t.y * s) as i32,
            right: self.at.0 + (t.right() * s) as i32,
            bottom: self.at.1 + (t.bottom() * s) as i32,
        };
        self.preview = crate::dock_preview::Preview::new(&item.windows, anchor, self.work, self.edge, self.dpi)
            .ok()
            .flatten();
    }

    pub fn close_preview_if_outside(&mut self) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let contains = |r: RECT| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
        let mut dock = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut dock);
        }
        if !contains(dock) && !self.preview.as_ref().is_some_and(|preview| contains(preview.bounds)) {
            self.preview = None;
            self.pointer_left();
        }
    }

    pub fn update_clock(&mut self) {
        if !self.options.clock {
            return;
        }
        let now = crate::clock::local_shown();
        let value = poni_core::datetime::fmt_clock(&now, true);
        let date = format!("{}/{}", now.day, now.month);
        if self.clock != value || self.date != date {
            self.clock = value;
            self.date = date;
            self.paint();
        }
    }

    fn update_language(&mut self) {
        if !self.options.language {
            return;
        }
        let thread = unsafe { GetWindowThreadProcessId(self.active, None) };
        let locale = unsafe { GetKeyboardLayout(thread) }.0 as usize as u32 & 0xffff;
        let mut name = [0u16; 16];
        let n = unsafe {
            windows::Win32::Globalization::GetLocaleInfoW(locale, windows::Win32::Globalization::LOCALE_SABBREVLANGNAME, Some(&mut name))
        };
        self.language = if n > 1 {
            String::from_utf16_lossy(&name[..n as usize - 1])
        } else {
            String::new()
        };
    }

    pub fn update_accent(&mut self, accent: Color) {
        if self.options.follow_theme && self.accent != accent {
            self.accent = accent;
            self.paint();
        }
    }

    pub fn update_status(&mut self, volume: crate::state::VolumeState, power: crate::state::PowerState) {
        if self.volume == volume && self.power == power {
            return;
        }
        let resize = self.power.has_battery != power.has_battery;
        self.volume = volume;
        self.power = power;
        if resize {
            self.refresh();
        } else {
            self.paint();
        }
    }

    pub fn update_badges(&mut self, badges: &std::collections::HashMap<String, u32>) {
        if self.options.badges && self.badges != *badges {
            self.badges = badges.clone();
            self.paint();
        }
    }

    pub fn update_net(&mut self, speed: &str) {
        if self.options.net_speed && self.net_speed != speed {
            self.net_speed = speed.to_owned();
            self.paint();
        }
    }

    pub fn visible_for_net(&self) -> bool {
        self.options.network && self.options.net_speed && !self.hidden && !self.tucked
    }

    pub fn wheel(&self, x: i32, y: i32, delta: i32) -> Action {
        if self.options.wheel_volume || self.item_at(x, y).is_some_and(|i| self.items[i].button == Button::Volume) {
            Action::VolumeWheel(delta.signum())
        } else {
            Action::None
        }
    }

    pub fn open_number(&mut self, number: usize, new_window: bool) -> Action {
        let index = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.button == Button::App)
            .nth(number)
            .map(|(i, _)| i);
        if let Some(i) = index {
            if new_window {
                launch(&self.items[i]);
                return Action::None;
            }
            return self.open(i);
        }
        Action::None
    }

    fn win_key(key: Option<u8>) {
        unsafe {
            keybd_event(VK_LWIN.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            if let Some(key) = key {
                keybd_event(key, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
            }
            keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if hidden == self.hidden {
            return;
        }
        self.hidden = hidden;
        if hidden {
            if let Some(glass) = &mut self.glass {
                glass.hide();
            }
            self.preview = None;
        }
        if hidden {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            self.paint();
        }
    }

    pub fn update_tray(&mut self, icons: &[crate::dock_tray::host::Icon], settings: &[crate::dock_tray::settings::IconSetting]) {
        let primary = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary).handle == self.monitor.handle;
        let visible = match self.options.tray {
            DockTray::None => false,
            DockTray::Primary => primary,
            DockTray::All => true,
        };
        if visible {
            let (shown, more) = crate::dock_tray::split_icons(icons, |i| {
                crate::dock_tray::settings::is_promoted(
                    settings,
                    match i.id {
                        crate::dock_tray::parse::TrayId::Guid(g) => Some(g),
                        _ => None,
                    },
                    i.uid,
                    &i.exe,
                )
            });
            self.tray_shown = crate::dock_tray::in_order(shown, &self.options.tray_order);
            self.tray_more = crate::dock_tray::in_order(more, &self.options.tray_order);
        } else {
            self.tray_shown.clear();
            self.tray_more.clear();
        }
        self.refresh();
    }

    pub fn tray_rects(&self) -> Vec<(crate::dock_tray::parse::TrayId, crate::dock_tray::RectI)> {
        let s = self.scale();
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let tray = item.tray.as_ref()?;
                let tile = self.tile(i);
                Some((
                    tray.id,
                    crate::dock_tray::RectI {
                        left: self.at.0 + (tile.x * s) as i32,
                        top: self.at.1 + (tile.y * s) as i32,
                        right: self.at.0 + (tile.right() * s) as i32,
                        bottom: self.at.1 + (tile.bottom() * s) as i32,
                    },
                ))
            })
            .collect()
    }

    fn tray_click(&self, i: usize, click: crate::dock_tray::click::TrayClick) {
        if let Some(icon) = self.items.get(i).and_then(|item| item.tray.as_ref()) {
            let t = self.tile(i).center();
            let s = self.scale();
            if let Some(uri) = crate::dock_tray::sign_page(icon.id) {
                let _ = std::process::Command::new("explorer.exe").arg(uri).spawn();
            } else {
                crate::dock_tray::click::post_click(icon, click, (self.at.0 + (t.x * s) as i32, self.at.1 + (t.y * s) as i32));
            }
        }
    }

    pub fn open(&mut self, i: usize) -> Action {
        let Some(item) = self.items.get(i) else { return Action::None };
        match item.button {
            Button::Tray => self.tray_click(i, crate::dock_tray::click::TrayClick::Left),
            Button::TrayOverflow => {
                self.tray_expanded = !self.tray_expanded;
                self.refresh();
            }
            Button::Search => return Action::Search,
            Button::Volume | Button::Network | Button::Quick => return Action::Control,
            Button::Mic => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg("ms-settings:sound-defaultinputproperties")
                    .spawn();
            }
            Button::Battery => match self.options.battery {
                DockBattery::Control => return Action::Control,
                DockBattery::Today => return Action::Today,
                DockBattery::Windows => {
                    let _ = std::process::Command::new("explorer.exe").arg("ms-settings:powersleep").spawn();
                }
            },
            Button::Language => Self::win_key(Some(b' ')),
            Button::Desktop => Self::win_key(Some(b'D')),
            Button::Clock => return Action::Today,
            Button::Start => Self::win_key(None),
            Button::App => {
                let active = unsafe { GetForegroundWindow() };
                let valid: Vec<_> = item.windows.iter().copied().filter(|h| unsafe { IsWindow(*h).as_bool() }).collect();
                if valid.is_empty() {
                    launch(item);
                } else if valid.len() == 1 && active == valid[0] {
                    unsafe {
                        let _ = ShowWindow(valid[0], SW_MINIMIZE);
                    }
                } else {
                    let next = valid.iter().position(|h| *h == active).map_or(0, |i| (i + 1) % valid.len());
                    unsafe {
                        if IsIconic(valid[next]).as_bool() {
                            let _ = ShowWindow(valid[next], SW_RESTORE);
                        }
                        let _ = SetForegroundWindow(valid[next]);
                    }
                }
            }
        }
        Action::None
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> Action {
        let (from_index, to_index) = (from, to);
        let (Some(from), Some(to)) = (self.items.get(from), self.items.get(to)) else {
            return Action::None;
        };
        if let (Some(a), Some(b)) = (&from.tray, &to.tray) {
            let mut order: Vec<_> = self
                .tray_shown
                .iter()
                .chain(self.tray_more.iter())
                .map(crate::dock_tray::order_key)
                .collect();
            let (a, b) = (crate::dock_tray::order_key(a), crate::dock_tray::order_key(b));
            if let (Some(i), Some(j)) = (order.iter().position(|x| x == &a), order.iter().position(|x| x == &b)) {
                let key = order.remove(i);
                order.insert(j, key);
                return Action::TrayOrder(order);
            }
        }
        let is_status = |item: &Item| {
            matches!(
                item.button,
                Button::Mic | Button::Network | Button::Volume | Button::Battery | Button::Quick | Button::Language
            )
        };
        if is_status(from) && is_status(to) {
            let mut order: Vec<_> = self
                .items
                .iter()
                .filter(|item| is_status(item))
                .map(|item| item.name.clone())
                .collect();
            if let (Some(i), Some(j)) = (order.iter().position(|x| x == &from.name), order.iter().position(|x| x == &to.name)) {
                let key = order.remove(i);
                order.insert(j, key);
                return Action::StatusOrder(order);
            }
        }
        if from.button == Button::App && to.button == Button::App && !from.pinned && !to.pinned {
            let item = self.items.remove(from_index);
            self.items.insert(to_index, item);
            self.hover = None;
            self.paint();
            return Action::None;
        }
        if from.button != Button::App || to.button != Button::App || !from.pinned || !to.pinned {
            return Action::None;
        }
        let Some(a) = self.pins.iter().position(|p| p == &from.path) else {
            return Action::None;
        };
        let Some(b) = self.pins.iter().position(|p| p == &to.path) else {
            return Action::None;
        };
        let path = self.pins.remove(a);
        self.pins.insert(b, path);
        Action::Pins(self.pins.clone())
    }

    pub fn menu(&mut self, i: Option<usize>) -> Action {
        if i.is_some_and(|i| self.items.get(i).is_some_and(|item| item.button == Button::Start)) {
            Self::win_key(Some(b'X'));
            return Action::None;
        }
        if let Some(i) = i.filter(|i| self.items.get(*i).is_some_and(|item| item.button == Button::Tray)) {
            self.tray_click(i, crate::dock_tray::click::TrayClick::Right);
            return Action::None;
        }
        let item = i.and_then(|i| self.items.get(i)).filter(|i| i.button == Button::App);
        let documents = item.map_or_else(crate::dock_jump::JumpList::default, |item| {
            crate::dock_jump::load_for_group(
                (!item.app_id.is_empty()).then_some(item.app_id.as_str()),
                &item.exe,
                Some(&item.path),
            )
        });
        let jump_items: Vec<_> = documents.sections.iter().flat_map(|section| &section.items).collect();
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return Action::None };
            if let Some(item) = item {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    1,
                    if item.pinned { w!("Unpin from dock") } else { w!("Pin to dock") },
                );
                let _ = AppendMenuW(menu, MF_STRING, 2, w!("Open new window"));
                if !item.windows.is_empty() {
                    let _ = AppendMenuW(menu, MF_STRING, 3, w!("Close windows"));
                }
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                let mut index = 100;
                for section in &documents.sections {
                    let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, &HSTRING::from(&section.title));
                    for item in &section.items {
                        let _ = AppendMenuW(menu, MF_STRING, index, &HSTRING::from(item.label.replace('&', "&&")));
                        index += 1;
                    }
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
            }
            let _ = AppendMenuW(menu, MF_STRING, 4, w!("Taskbar settings"));
            let _ = AppendMenuW(menu, MF_STRING, 5, w!("Disable dock / restore Windows taskbar"));
            let _ = AppendMenuW(menu, MF_STRING, 6, w!("Task Manager"));
            let _ = AppendMenuW(menu, MF_STRING, 7, w!("Quit Oyenza Studio"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd);
            let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, p.x, p.y, 0, self.hwnd, None).0;
            let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            match choice {
                1 => {
                    if let Some(item) = item {
                        if item.pinned {
                            self.pins.retain(|p| p != &item.path);
                        } else {
                            self.pins.push(if item.app_id.contains('!') && !item.path.ends_with(".lnk") {
                                format!("shell:AppsFolder\\{}", item.app_id)
                            } else {
                                item.path.clone()
                            });
                        }
                        return Action::Pins(self.pins.clone());
                    }
                }
                2 => {
                    if let Some(item) = item {
                        launch(item);
                    }
                }
                3 => {
                    if let Some(item) = item {
                        for hwnd in &item.windows {
                            let _ = PostMessageW(*hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                    }
                }
                4 => return Action::Settings,
                5 => return Action::Disable,
                6 => {
                    let _ = std::process::Command::new("taskmgr.exe").spawn();
                }
                7 => return Action::Quit,
                n if n >= 100 => {
                    if let Some(item) = jump_items.get((n - 100) as usize) {
                        crate::dock_jump::launch_item(&item.action);
                    }
                }
                _ => {}
            }
        }
        Action::None
    }

    pub fn paint(&mut self) {
        if self.hidden {
            return;
        }
        let s = self.scale();
        if self.tucked {
            if let Some(glass) = &mut self.glass {
                glass.hide();
            }
            let (w, h) = if self.vertical() {
                (3, (self.size.1 * s).ceil() as i32)
            } else {
                ((self.size.0 * s).ceil() as i32, 3)
            };
            let at = match self.edge {
                DockEdge::Auto | DockEdge::Bottom => (self.at.0, self.work.bottom - h),
                DockEdge::Top => (self.at.0, self.work.top),
                DockEdge::Left => (self.work.left, self.at.1),
                DockEdge::Right => (self.work.right - w, self.at.1),
            };
            if self.gfx.set_surface(w, h).is_ok() {
                if let Ok(mut c) = self.gfx.begin(RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                }) {
                    c.fill_rrect(Rect::new(0.0, 0.0, w as f32 / s, h as f32 / s), 0.0, Color::white(0.16));
                }
                let _ = self.gfx.end();
                let _ = self.gfx.present(at.0, at.1);
                unsafe {
                    if !IsWindowVisible(self.hwnd).as_bool() {
                        let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
            }
            return;
        }
        let (w, h) = ((self.size.0 * s).ceil() as i32, (self.size.1 * s).ceil() as i32);
        if self.gfx.set_surface(w, h).is_err() {
            return;
        }
        self.gfx.set_look(poni_core::look::glass(false));
        let full = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let card = self.card();
        let radius = if self.options.floating { 20.0 } else { 8.0 };
        if let Some(glass) = &mut self.glass {
            let rect = RECT {
                left: self.at.0 + (card.x * s).round() as i32,
                top: self.at.1 + (card.y * s).round() as i32,
                right: self.at.0 + (card.right() * s).round() as i32,
                bottom: self.at.1 + (card.bottom() * s).round() as i32,
            };
            if glass.show(self.hwnd, rect, (radius * s).round() as i32).is_err() {
                self.glass = None;
            }
        }
        let tiles: Vec<_> = (0..self.items.len()).map(|i| self.tile(i)).collect();
        let vertical = self.vertical();
        if let Ok(mut c) = self.gfx.begin(full) {
            let background = Color::lerp(
                Color::rgba(0.08, 0.08, 0.10, 1.0),
                self.accent,
                if self.options.follow_theme { 0.08 } else { 0.0 },
            );
            c.fill_rrect(
                card,
                radius,
                background.with_alpha(self.options.opacity.clamp(30, 100) as f32 / 100.0),
            );
            c.stroke_rrect(card, radius, Color::white(0.13), 1.0);
            for (i, item) in self.items.iter().enumerate() {
                let t = tiles[i];
                let hovered = Some(i) == self.hover;
                let active = item.windows.contains(&self.active);
                if active || hovered {
                    c.fill_rrect(t, 10.0, Color::white(if active { 0.20 } else { 0.10 }));
                }
                let grow = if self.options.zoom && hovered && item.button == Button::App {
                    6.0 * self.zoom_progress
                } else {
                    0.0
                };
                let icon_size = (t.w * 0.68 * self.options.icon_scale.clamp(100, 150) as f32 / 100.0 + grow).min(t.w + 4.0);
                let inset = (t.w - icon_size) / 2.0;
                let r = Rect::new(t.x + inset, t.y + inset, t.w - 2.0 * inset, t.h - 2.0 * inset);
                let glyph = match item.button {
                    Button::Start => Some(Icon::Windows),
                    Button::Search => Some(Icon::Search),
                    Button::Volume => Some(if self.volume.muted {
                        Icon::VolumeMute
                    } else if self.volume.level < 0.5 {
                        Icon::VolumeLow
                    } else {
                        Icon::Volume
                    }),
                    Button::TrayOverflow => Some(Icon::Tray),
                    Button::Mic => Some(Icon::Mic),
                    Button::Network => Some(Icon::Gauge),
                    Button::Battery => Some(if self.power.charging { Icon::Bolt } else { Icon::Battery }),
                    Button::Quick => Some(Icon::Sliders),
                    Button::Clock | Button::App | Button::Tray | Button::Language | Button::Desktop => None,
                };
                if item.button == Button::Start && self.options.start_logo == DockStartLogo::Windows {
                    let d = r.w / 2.0 - 1.0;
                    for (n, color) in [0xF25022, 0x7FBA00, 0x00A4EF, 0xFFB900].into_iter().enumerate() {
                        c.fill_rrect(
                            Rect::new(r.x + (n % 2) as f32 * (d + 2.0), r.y + (n / 2) as f32 * (d + 2.0), d, d),
                            0.0,
                            Color::hex(color),
                        );
                    }
                } else if let Some(glyph) = glyph {
                    let color = if item.button == Button::Start && self.options.start_logo == DockStartLogo::Accent {
                        self.accent
                    } else {
                        Color::white(0.9)
                    };
                    c.icon(glyph, r, color);
                    if item.button == Button::Network && self.options.net_speed {
                        c.text(
                            &self.net_speed,
                            Rect::new(t.x, t.bottom() - 13.0, t.w, 13.0),
                            &TextStyle::caption().center(),
                        );
                    }
                    if item.button == Button::Battery {
                        c.text(
                            &format!("{}%", self.power.percent),
                            Rect::new(t.x, t.bottom() - 13.0, t.w, 13.0),
                            &TextStyle::caption().center(),
                        );
                    }
                } else if item.button == Button::Clock {
                    c.text(&self.clock, Rect::new(t.x, t.y, t.w, t.h / 2.0), &TextStyle::caption().center());
                    c.text(
                        &self.date,
                        Rect::new(t.x, t.center().y, t.w, t.h / 2.0),
                        &TextStyle::caption().center(),
                    );
                } else if item.button == Button::Language {
                    c.text(&self.language, t, &TextStyle::caption().center());
                } else if item.button == Button::Desktop {
                    if self.options.desktop_line || hovered {
                        c.fill_rrect(Rect::new(t.center().x - 1.0, t.y + 4.0, 2.0, t.h - 8.0), 1.0, Color::white(0.5));
                    }
                } else if let Some(image) = &item.icon {
                    c.image(image, r, 0.0);
                } else {
                    c.icon(Icon::App, r, Color::white(0.7));
                }
                if item.button == Button::App && self.options.badges {
                    let count = self
                        .badges
                        .get(&item.app_id.to_ascii_lowercase())
                        .or_else(|| self.badges.get(&item.name.to_ascii_lowercase()))
                        .or_else(|| self.badges.get(&name_of(&item.exe).to_ascii_lowercase()))
                        .copied()
                        .unwrap_or(0);
                    if count > 0 {
                        let badge = Rect::new(t.right() - 19.0, t.y, 19.0, 19.0);
                        c.fill_rrect(badge, 9.5, Color::hex(0xE5484D));
                        c.text(
                            &if count > 99 { "99+".to_owned() } else { count.to_string() },
                            badge,
                            &TextStyle::caption().center(),
                        );
                    }
                }
                if !item.windows.is_empty() {
                    let ink = if active { Color::hex(0xF4A7BC) } else { Color::white(0.7) };
                    let mark = if vertical {
                        Rect::new(t.right() - 3.0, t.center().y - 5.0, 3.0, 10.0)
                    } else {
                        Rect::new(t.center().x - 5.0, t.bottom() - 3.0, 10.0, 3.0)
                    };
                    c.fill_rrect(mark, 1.5, ink);
                }
                if hovered && !vertical {
                    let label = Rect::new(
                        (t.center().x - 80.0).clamp(0.0, (card.w - 160.0).max(0.0)),
                        if self.edge == DockEdge::Top { card.bottom() + 2.0 } else { 2.0 },
                        160.0_f32.min(card.w),
                        24.0,
                    );
                    c.fill_rrect(label, 10.0, Color::rgba(0.08, 0.08, 0.10, 0.92));
                    c.text(&item.name, label, &TextStyle::footnote().weight(Weight::Semibold).center());
                }
            }
        }
        let _ = self.gfx.end();
        let _ = self.gfx.present(self.at.0, self.at.1);
        unsafe {
            if !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}
