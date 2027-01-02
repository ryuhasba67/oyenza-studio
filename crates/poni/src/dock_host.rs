//! Optional Windows dock. Windows shell events refresh the task list; painting
//! happens only for a changed list, pointer interaction or visible clock.

use crate::gfx::{Gfx, Image, ImageData, TextStyle, Weight};
use crate::icons::Icon;
use crate::seasonal::Season;
use poni_core::geom::{Color, Rect};
use poni_core::settings::{
    DockAlign, DockApps, DockBattery, DockEdge, DockHide, DockOptions, DockSpeed, DockStartLogo, DockTray, Theme,
};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, WIN32_FIND_DATAW};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, GetCapture, GetKeyboardLayout, ReleaseCapture, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_LWIN,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, IShellLinkW, SHAppBarMessage, SHGetFileInfoW, ShellLink, ABE_BOTTOM,
    ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETTASKBARPOS, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, HDROP, SHFILEINFOW,
    SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("Studio.Dock");
pub const TRAY_MENU_TIMER: usize = 4;
const PAD: f32 = 6.0;
const GAP: f32 = 4.0;
const LABEL_ZONE: f32 = 40.0;
const TIP_WIDTH: f32 = 212.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Start,
    Search,
    Volume,
    Clock,
    App,
    Tray,
    TrayOverflow,
    Trash,
    Mic,
    Network,
    Battery,
    Quick,
    Language,
    Desktop,
}

#[cfg(test)]
#[path = "dock_tests.rs"]
mod tests;
#[path = "dock_bin.rs"]
pub(crate) mod dock_bin;
#[path = "dock_context.rs"]
pub(crate) mod dock_context;
#[path = "dock_start.rs"]
pub(crate) mod dock_start;
#[path = "dock_menu.rs"]
mod dock_menu;
#[path = "dock_motion.rs"]
mod dock_motion;
use dock_motion::{lens, Motion};
use dock_motion::Slide;

#[derive(Clone)]
struct Item {
    button: Button,
    name: String,
    path: String,
    exe: String,
    app_id: String,
    icon: Option<Image>,
    motion: Motion,
    windows: Vec<HWND>,
    pinned: bool,
    tray: Option<crate::dock_tray::host::Icon>,
}


impl Item {
    fn cell(icon: &Option<crate::dock_tray::host::Icon>, old: &[Item]) -> Self {
        icon.as_ref().map_or_else(|| Item::button(Button::Tray, ""), |t| Item::tray(t, old))
    }

    fn tray(icon: &crate::dock_tray::host::Icon, old: &[Item]) -> Self {
        let previous = old.iter().find(|item| item.tray.as_ref().is_some_and(|t| t.id == icon.id));
        let last_image = previous.and_then(|item| item.icon.clone());
        let last_handle = previous.and_then(|item| item.tray.as_ref()?.icon.as_ref()).map(|i| i.handle());
        let handle = icon.icon.as_ref().map(|i| i.handle());
        let image = handle.filter(|h| Some(*h) != last_handle || last_image.is_none())
            .and_then(image_from_icon)
            .or(last_image)
            .or_else(|| (!icon.exe.is_empty()).then(|| app_icon(&icon.exe)).flatten());
        Self {
            button: Button::Tray,
            name: if icon.tip.trim().is_empty() {
                name_of(&icon.exe)
            } else {
                icon.tip.clone()
            },
            path: String::new(),
            exe: icon.exe.clone(),
            app_id: String::new(),
            icon: image,
            motion: Motion::default(),
            windows: Vec::new(),
            pinned: false,
            tray: Some(icon.clone()),
        }
    }

    fn width(&self, side: f32) -> f32 {
        if self.support() && self.button != Button::Trash { side.min(30.0) } else { side }
    }

    fn gap(&self, prior: Option<&Item>) -> f32 {
        match prior {
            None => 0.0,
            Some(p) if self.divider_before(p) => 14.0,
            _ if self.support() => 2.0,
            _ => GAP,
        }
    }

    fn support(&self) -> bool {
        matches!(self.button, Button::Volume | Button::Tray | Button::TrayOverflow | Button::Desktop | Button::Trash)
    }

    fn divider_before(&self, prior: &Item) -> bool {
        (prior.button == Button::Trash || (self.support() && !prior.support())) ||
            (self.button == Button::App && prior.button == Button::App && prior.pinned && !self.pinned)
    }

    fn button(button: Button, name: &str) -> Self {
        Self {
            button,
            name: name.into(),
            path: String::new(),
            exe: String::new(),
            app_id: String::new(),
            icon: None,
            motion: Motion::default(),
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
    StartFiles(Vec<String>),
    TrayOrder(Vec<String>, Vec<String>, Vec<String>),
    CheckTray,
    ToggleTray,
    LoadStart,
    RestoreStartPins,
    WindowsMenu(dock_context::Request),
    WindowsCommand(Box<dock_context::Commands>, dock_context::Command),
    EmptyBin,
    StatusOrder(Vec<String>),
    VolumeWheel(i32),
}

#[derive(Default)]
struct Cat {
    game: bool,
    night: bool,
    playing: bool,
    notes: crate::oyen::Notes,
    now: f64,
    wiggle: f32,
}

impl Cat {
    fn draw(&self, c: &mut crate::gfx::Canvas, tile: Rect, accent: Color, season: Season) {
        use crate::oyen;
        let center = tile.center();
        if self.game {
            let (frame, _) = oyen::rest(None, self.night, None);
            oyen::gaming(c, &frame, center, accent, season);
        } else if self.playing {
            let base = poni_core::geom::Point::new(center.x, center.y + 12.0);
            oyen::singing(c, &self.notes, self.now, base, tile, (tile.w * 0.54).min(25.0), season);
        } else {
            let (frame, _) = oyen::rest(None, self.night, None);
            let saved = c.save_transform();
            if self.wiggle > 0.0 {
                use windows::Foundation::Numerics::Matrix3x2;
                let phase = self.wiggle / 0.44 * std::f32::consts::PI;
                let (sin, cos) = (0.085 * phase.sin() * (phase * 4.0).sin()).sin_cos();
                let (x,y) = (center.x, center.y + 10.0);
                c.restore_transform(Matrix3x2 { M11: cos, M12: sin, M21: -sin, M22: cos,
                    M31: x*(1.0-cos)+y*sin, M32: y*(1.0-cos)-x*sin } * saved);
            }
            oyen::peek(c, &frame, center.x, center.y + 12.0, tile.w.min(44.0) * 0.62, tile.y, season);
            c.restore_transform(saved);
        }
    }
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
    tray_more: Vec<Option<crate::dock_tray::host::Icon>>,
    tray_expanded: bool,
    tray_reveal: Slide,
    tray_cache: Vec<Item>,
    pub tray_update_pending: bool,
    tray_available: bool,
    bin_full: Option<bool>,
    bin_icon: Option<Image>,
    options: DockOptions,
    edge: DockEdge,
    slide: Slide,
    rim_x: poni_core::spring::Spring,
    rim_height: poni_core::spring::Spring,
    last_tick: Option<f64>,
    compact: f32,
    initialized: bool,
    work: RECT,
    monitor: crate::window::MonitorInfo,
    auto_hide: bool,
    tucked: bool,
    dpi: u32,
    at: (i32, i32),
    size: (f32, f32),
    rail: Rect,
    tile: f32,
    active: HWND,
    hidden: bool,
    clock: String,
    accent: Color,
    surface: crate::dock_glass::Surface,
    season: Season,
    date: String,
    language: String,
    volume: crate::state::VolumeState,
    power: crate::state::PowerState,
    badges: std::collections::HashMap<String, u32>,
    net_speed: String,
    pub hover: Option<usize>,
    pub tracking: bool,
    pub pressed: Option<usize>,
    reduce_motion: bool,
    press_origin: (i32, i32),
    drag_target: Option<usize>,
    drag_point: Option<poni_core::geom::Point>,
    drag_dirty: bool,
    tray_escape: bool,
    // Callback window and the foreground window before posting the right click.
    tray_menu: Option<(HWND, HWND)>,
    positions: Vec<(f32, f32)>,
    tile_cache: Vec<Rect>,
    cat: Cat,
    cat_dirty: bool,
    pub(super) menu: Option<dock_menu::Menu>,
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

// Bounded UI-thread cache. Remember unavailable icons too, to avoid shell calls on animation frames.
pub fn app_icon(path: &str) -> Option<Image> {
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::VecDeque<(String, Option<Image>)>> = Default::default();
    }
    CACHE.with(|cache| {
        if let Some((_, image)) = cache.borrow().iter().find(|(key, _)| key == path) {
            return image.clone();
        }
        let image = icon_of(path);
        let mut cache = cache.borrow_mut();
        if cache.len() >= 64 { cache.pop_front(); }
        cache.push_back((path.to_owned(), image.clone()));
        image
    })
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
    let resolved = resolve_target(path, true);
    let path = if resolved.is_empty() { path } else { &resolved };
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

pub(crate) fn image_from_icon(handle: HICON) -> Option<Image> {
    unsafe {
        let mut icon = ICONINFO::default();
        let got = GetIconInfo(handle, &mut icon);
        let image = got.ok().and_then(|_| {
            let mut bmp = BITMAP::default();
            let monochrome = icon.hbmColor.is_invalid();
            let bitmap = if monochrome { icon.hbmMask } else { icon.hbmColor };
            GetObjectW(
                bitmap,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut core::ffi::c_void),
            );
            let (w, h) = (bmp.bmWidth, bmp.bmHeight);
            if w <= 0 || h <= 0 || (monochrome && h % 2 != 0) {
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
                bitmap,
                0,
                h as u32,
                Some(px.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            );
            let needs_mask = !monochrome && px.chunks_exact(4).all(|p| p[3] == 0);
            let mut mask = Vec::new();
            if needs_mask && !icon.hbmMask.is_invalid() {
                mask.resize(px.len(), 0u8);
                if GetDIBits(dc, icon.hbmMask, 0, h as u32, Some(mask.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS) != h {
                    mask.clear();
                }
            }
            ReleaseDC(None, dc);
            if lines != h {
                return None;
            }
            if monochrome {
                // A monochrome HICON packs the AND mask above the XOR image.
                let half = px.len()/2;
                let (and, xor) = px.split_at_mut(half);
                for (out, colour) in and.chunks_exact_mut(4).zip(xor.chunks_exact(4)) {
                    let ink = colour[0];
                    let opaque = out[0] == 0 || ink != 0;
                    out.copy_from_slice(&[ink, ink, ink, if opaque { 255 } else { 0 }]);
                }
                px.truncate(half);
                return Some(ImageData::new(w as u32, (h/2) as u32, px));
            }
            if needs_mask {
                for (i,p) in px.chunks_exact_mut(4).enumerate() {
                    p[3] = 255 - mask.get(i*4).copied().unwrap_or(0);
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
    resolve_target(path, false)
}

fn resolve_target(path: &str, for_icon: bool) -> String {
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
            // Games can share a launcher but specify different artwork on each link.
            let mut index = 0;
            if for_icon && link.GetIconLocation(&mut buf, &mut index).is_ok() && buf[0] != 0 {
                let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
                let location = crate::dock_jump::expand_env(&String::from_utf16_lossy(&buf[..end]));
                let location = location.trim_matches('"').replace('/', "\\");
                let icon = std::path::Path::new(&location);
                if icon.is_absolute() && location.as_bytes().get(1) == Some(&b':') && icon.is_file() {
                    // For indexed resources let the shell read the shortcut itself.
                    let direct = index == 0 && icon.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico") || e.eq_ignore_ascii_case("exe"));
                    return Ok(if direct { location } else { path.to_owned() });
                }
            }
            buf[0] = 0;
            let mut data = WIN32_FIND_DATAW::default();
            if link.GetPath(&mut buf, &mut data, 0).is_err() || buf[0] == 0 {
                // Arke's portable shortcuts may expose only the working folder.
                // Try its matching exe for artwork only. Launch the original .lnk.
                if !for_icon { return Ok(String::new()); }
                link.GetWorkingDirectory(&mut buf)?;
                let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
                let folder = String::from_utf16_lossy(&buf[..end]);
                let dir = std::path::Path::new(&folder);
                let Some(stem) = std::path::Path::new(path).file_stem() else { return Ok(String::new()) };
                if dir.is_absolute() && folder.as_bytes().get(1) == Some(&b':') {
                    let exe = dir.join(format!("{}.exe", stem.to_string_lossy()));
                    if exe.is_file() { return Ok(exe.to_string_lossy().into_owned()); }
                }
                return Ok(String::new());
            }
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            Ok(String::from_utf16_lossy(&buf[..end]))
        })();
        result.unwrap_or_default()
    }
}

fn volume_icon(volume: crate::state::VolumeState) -> Icon {
    if volume.muted { Icon::VolumeMute } else if volume.level < 0.5 { Icon::VolumeLow } else { Icon::Volume }
}

// Windows can report the desktop as a monitor-sized or maximized window.
fn desktop_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "SHELLDLL_DefView" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn desktop_window(fg: HWND) -> bool {
    unsafe {
        if fg.is_invalid() || fg == GetDesktopWindow() || fg == GetShellWindow() || IsIconic(fg).as_bool() { return true; }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class);
        desktop_class(&String::from_utf16_lossy(&class[..n.max(0) as usize]))
    }
}

fn centered(center: f32, extent: f32, limit: f32) -> f32 {
    (center - extent * 0.5).clamp(0.0, (limit - extent).max(0.0))
}

fn clean_label(name: &str) -> &str {
    let mut value = name.trim();
    for suffix in [".lnk", ".exe"] {
        if let Some(stem) = value.get(..value.len().saturating_sub(4)) {
            if value[stem.len()..].eq_ignore_ascii_case(suffix) { value = stem.trim_end(); }
        }
    }
    value
}

fn app_label(path: &str) -> String {
    if std::path::Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        return crate::services::sysmon::file_description(path).unwrap_or_else(|| name_of(path));
    }
    crate::dock_pins::display_name(path).unwrap_or_else(|| name_of(path))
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

pub(crate) fn switch_windows() -> Vec<HWND> {
    tasks(true).into_iter().map(|(hwnd, _, _)| hwnd).collect()
}

fn tasks(handles_only: bool) -> Vec<(HWND, String, String)> {
    unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> BOOL {
        let (handles_only, list) = unsafe { &mut *(lp.0 as *mut (bool, Vec<(HWND, String, String)>)) };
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
            if *handles_only {
                list.push((hwnd, String::new(), String::new()));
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
                // Some Settings frames expose only ApplicationFrameHost to the parent process.
                let settings = path.to_ascii_lowercase().ends_with("\\systemsettings.exe")
                    || app_id.to_ascii_lowercase().starts_with("windows.immersivecontrolpanel_")
                    || (path.to_ascii_lowercase().ends_with("\\applicationframehost.exe") && {
                        let mut title = [0u16; 64];
                        let n = GetWindowTextW(hwnd, &mut title).max(0) as usize;
                        matches!(String::from_utf16_lossy(&title[..n]).as_str(), "Settings" | "Cài đặt")
                    });
                if settings {
                    let id = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
                    list.push((hwnd, format!("shell:AppsFolder\\{id}"), id.into()));
                } else {
                    list.push((hwnd, path, app_id));
                }
            }
        }
        BOOL(1)
    }
    let mut result = (handles_only, Vec::new());
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut result as *mut _ as isize));
    }
    result.1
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
            tray_reveal: Slide::default(),
            tray_cache: Vec::new(),
            tray_update_pending: false,
            tray_available: false,
            bin_full: None,
            bin_icon: None,
            options: options.clone(),
            edge,
            slide: Slide::default(),
            rim_x: poni_core::spring::Spring::new(0.0, 2025.0, 90.0),
            rim_height: poni_core::spring::Spring::new(0.0, 900.0, 60.0),
            last_tick: None,
            compact: 0.0,
            initialized: false,
            work,
            monitor,
            auto_hide: false,
            tucked: false,
            dpi,
            at: (0, 0),
            size: (1.0, 1.0),
            rail: Rect::new(0.0,0.0,1.0,1.0),
            tile: 48.0,
            active: HWND::default(),
            hidden: false,
            clock: String::new(),
            accent: Color::hex(0xF4A7BC),
            surface: Default::default(),
            season: Season::None,
            date: String::new(),
            language: String::new(),
            volume: Default::default(),
            power: Default::default(),
            badges: Default::default(),
            net_speed: String::new(),
            hover: None,
            tracking: false,
            pressed: None,
            reduce_motion: crate::settings_host::animations_off(),
            press_origin: (0, 0),
            drag_target: None,
            drag_point: None,
            drag_dirty: false,
            tray_escape: false,
            tray_menu: None,
            positions: Vec::new(),
            tile_cache: Vec::new(),
            cat: Cat::default(),
            cat_dirty: false,
            menu: None,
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
        let desktop = desktop_window(fg);
        let maximized = !desktop && here && unsafe { IsZoomed(fg).as_bool() };
        let mut bounds = RECT::default();
        let fullscreen = !desktop && here && unsafe { GetWindowRect(fg, &mut bounds) }.is_ok() && bounds == self.monitor.rect;
        self.apply_visibility(away, desktop, maximized, fullscreen || island_fullscreen);
        self.raise_edge_if_covered();
    }

    // A covered auto-hide strip receives no WM_MOUSEMOVE.
    pub fn raise_edge_if_covered(&self) {
        if self.hidden || !self.auto_hide || self.menu.is_some() || self.preview.is_some() || self.tray_menu.is_some() {
            return;
        }
        let topmost = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) } & WS_EX_TOPMOST.0 as isize != 0;
        if !topmost || crate::services::fullscreen::window_above(self.hwnd).is_some() {
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn apply_visibility(&mut self, away: bool, desktop: bool, maximized: bool, fullscreen: bool) {
        // Opening Start over a game can trigger another fullscreen notification
        // before the launcher takes focus. Keep its owner visible until dismissal.
        if !away && self.menu.as_ref().is_some_and(|menu| menu.is_start()) {
            return;
        }
        // Hide the entire window, including the auto-hide hit strip. Borderless
        // games can keep IsZoomed set when switching modes with Alt+Enter.
        let hide_full = !desktop && self.options.hide_fullscreen && fullscreen;
        self.set_hidden(away || hide_full);
        if self.hidden || self.menu.is_some() { return; }
        let auto = self.options.hide == DockHide::Maximized && !desktop && maximized;
        if auto != self.auto_hide || (!auto && self.tucked) {
            self.auto_hide = auto;
            self.slide_to(auto && !self.tracking && self.preview.is_none() && self.tray_menu.is_none());
        }
    }

    fn slide_to(&mut self, tucked: bool) {
        if self.tucked == tucked { return; }
        self.tucked = tucked;
        self.slide.set_target(if tucked { 100.0 } else { 0.0 });
        if tucked {
            self.hover = None;
            self.reset_lens();
        }
    }

    pub fn reveal(&mut self) -> bool {
        if self.hidden || !self.tucked {
            return false;
        }
        self.slide_to(false);
        true
    }

    pub fn pointer_left(&mut self) {
        if self.pressed.is_some() || self.menu.is_some() || self.tray_menu.is_some() { return; }
        self.dismiss_tray();
        if self.auto_hide && !self.tucked {
            self.slide_to(true);
        }
    }

    fn vertical(&self) -> bool {
        matches!(self.edge, DockEdge::Left | DockEdge::Right)
    }
    fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    pub fn refresh(&mut self) {
        if self.pressed.is_some() { return; }
        // This flag describes the layout in items/positions. A press freezes
        // those arrays, even if the close animation finishes before mouse-up.
        if self.tray_more.is_empty() { self.tray_reveal.snap(0.0); self.end_tray_menu(); }
        self.tray_expanded = self.tray_reveal.target > 0.0 || !self.tray_reveal.is_settled();
        if self.tray_expanded { self.tray_cache.clear(); }
        let hovered = self.hover.and_then(|i| self.items.get(i))
            .map(|item| (item.button, item.path.clone(), item.tray.as_ref().map(|t| t.id), item.windows.clone()));
        let animate = self.initialized && !self.tucked && !self.hidden;
        self.initialized = true;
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
                    name: app_label(path),
                    path: path.clone(),
                    exe: target(path),
                    app_id: shortcut_app_id(path),
                    icon: icon_of(path),
                    motion: Motion::default(),
                    windows: Vec::new(),
                    pinned: true,
                    tray: None,
                }
            };
            item.pinned = true;
            item.windows.clear();
            apps.push(item);
        }
        for (hwnd, path, app_id) in if cfg!(test) { Vec::new() } else { tasks(false) } {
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
                        name: if crate::dock_pins::app_id(&path).is_some() { "Settings".into() } else { app_label(&path) },
                        path: path.clone(),
                        exe: path.clone(),
                        app_id: app_id.clone(),
                        icon: icon_of(&path),
                        motion: Motion::default(),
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
        let active = unsafe { GetForegroundWindow() };
        for app in &mut apps {
            let running_only = self.options.apps == DockApps::Running && app.pinned;
            if animate && running_only && app.windows.is_empty() && (app.motion.running.target > 0.0 || app.motion.closing) {
                app.motion.close();
                continue;
            }
            let entering = (running_only && app.motion.running.target == 0.0 && !app.motion.closing)
                || !app.pinned && !old_order.iter().any(|(exe, id)| exe == &app.exe && id == &app.app_id);
            let minimized = !app.windows.is_empty() && app.windows.iter().all(|&h| unsafe { IsIconic(h).as_bool() });
            app.motion.sync(app.windows.len(), minimized, app.windows.contains(&active), animate, entering);
        }
        // Keep the old artwork until its slot has shrunk. A rapid reopen
        // reuses it above, preserving momentum without another icon lookup.
        if animate && self.options.apps != DockApps::Pinned {
            for old_app in old.iter().filter(|i| i.button == Button::App && !i.pinned) {
                let mut closing = old_app.clone();
                closing.windows.clear();
                closing.motion.close();
                apps.push(closing);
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
            DockApps::Running => !i.windows.is_empty() || i.motion.closing,
        });
        let mut items = Vec::new();
        // Keep the mascot in a stable slot even when running apps come and go.
        // Only the Start flyout is centred on the rail.
        if self.options.start {
            items.push(Item::button(Button::Start, "Start"));
        }
        if self.options.search {
            items.push(Item::button(Button::Search, "Search"));
        }
        items.extend(apps);
        let mut bin=Item::button(Button::Trash, "Recycle Bin");
        bin.icon=self.bin_icon.clone();
        items.push(bin);
        if self.tray_available {
            items.push(Item::button(Button::TrayOverflow, "Hidden items · Drag to rearrange"));
        }
        let tray_start = items.len();
        items.extend(self.tray_shown.iter().map(|t| Item::tray(t, &old)));
        if self.tray_expanded {
            items.extend(self.tray_more.iter().map(|t| Item::cell(t, &old)));
        }
        let insert_at = tray_start + self.tray_shown.len();
        items.insert(insert_at, Item::button(Button::Desktop, "Show desktop"));
        if self.options.sound {
            items.insert(insert_at, Item::button(Button::Volume, "Volume"));
        }
        // The shell can refresh while the pointer is stationary. Keep control
        // animation progress just as we do for pinned and running apps above.
        for item in items.iter_mut().filter(|item| item.button != Button::App) {
            if let Some(previous) = old.iter().find(|previous| {
                previous.button == item.button
                    && previous.tray.as_ref().map(|icon| icon.id) == item.tray.as_ref().map(|icon| icon.id)
            }) {
                item.motion = previous.motion;
            }
        }
        self.items = items;
        self.active = active;

        // Shell notifications (including our preview appearing) must not restart hover.
        self.layout();
        let mut cursor = POINT::default();
        let same_item = |item: &Item| {
            hovered.as_ref().is_some_and(|(button, path, tray, windows)| {
                item.button == *button && item.path == *path && item.tray.as_ref().map(|t| t.id) == *tray
                    && item.windows.len() == windows.len() && windows.iter().all(|h| item.windows.contains(h))
            })
        };
        // A tray refresh can move the icon or catch the pointer between windows.
        // Only a change in the preview's group should invalidate it here.
        let owner = self.preview.as_ref().and_then(|_| self.items.iter().position(same_item));
        if owner.is_none() { self.preview = None; }
        let tracking = self.tracking && unsafe { GetCursorPos(&mut cursor) }.is_ok();
        let next = owner.or_else(|| if tracking {
            self.item_at(cursor.x - self.at.0, cursor.y - self.at.1)
        } else {
            self.hover.filter(|&i| self.items.get(i).is_some_and(same_item))
        });
        self.hover = next.filter(|&i| !self.tucked && !self.items[i].motion.closing && self.menu.is_none());
        if tracking && !self.tucked && self.menu.is_none() {
            self.aim(cursor.x - self.at.0, cursor.y - self.at.1, self.hover);
        }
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
        if self.start_at(point.x, point.y) {
            return Action::StartFiles(files);
        }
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
        let count = self.bar_count().max(1) as f32;
        let separators = self.items[..self.bar_count()].windows(2).filter(|w| w[1].divider_before(&w[0])).count() as f32;
        let edge_gap = if self.options.floating {
            self.options.gap.min(24) as f32
        } else {
            0.0
        };
        let available = (length - 2.0 * (edge_gap + PAD) - separators * (14.0 - GAP)).max(1.0);
        self.tile = (self.options.size.clamp(32, 72) as f32).min(((available + GAP) / count - GAP).max(1.0));
        self.positions.clear();
        let mut cursor = 0.0;
        for (i, item) in self.items[..self.bar_count()].iter().enumerate() {
            cursor += item.gap(i.checked_sub(1).map(|j| &self.items[j]));
            let width = item.width(self.tile);
            self.positions.push((cursor + width / 2.0, width));
            cursor += width;
        }
        let content = cursor + 2.0 * PAD;
        let long = if self.options.full_width {
            length - 2.0 * edge_gap
        } else {
            content.min(length - 2.0 * edge_gap)
        };
        let short = if self.options.height == 0 { self.tile + 2.0 * PAD } else { self.options.height.clamp(32, 104) as f32 };
        // Paint outside the rail without changing its hit boxes. Only the display
        // edge can displace a flyout from the button that opened it.
        let zone = self.zone(long);
        let overhang = if self.tray_expanded { TIP_WIDTH } else { TIP_WIDTH * 0.5 };
        let margin = ((length - long) * 0.5).clamp(0.0, overhang);
        let leading = if vertical && self.options.vertical_align == DockAlign::Start { 0.0 } else { margin };
        let along = long + leading + margin;
        let outer = if self.options.hide == DockHide::Never { 0.0 } else { edge_gap };
        self.rail = match self.edge {
            DockEdge::Left => Rect::new(outer, leading, short, long),
            DockEdge::Right => Rect::new(zone, leading, short, long),
            DockEdge::Top => Rect::new(leading, outer, long, short),
            _ => Rect::new(leading, zone, long, short),
        };
        self.size = if vertical {
            (short + zone + outer, along)
        } else {
            (along, short + zone + outer)
        };
        let w = (self.size.0 * s).ceil() as i32;
        let h = (self.size.1 * s).ceil() as i32;
        let gap = ((edge_gap - outer) * s).round() as i32;
        let cx = self.work.left + (self.work.right - self.work.left - w) / 2;
        let cy = if vertical && self.options.vertical_align == DockAlign::Start {
            self.work.top + (edge_gap * s).round() as i32
        } else {
            self.work.top + (self.work.bottom - self.work.top - h) / 2
        };
        self.arrange();
        let reserved = self.reserve(((short + edge_gap) * s).ceil() as i32);
        let work = reserved.unwrap_or(self.work);
        self.at = match self.edge {
            DockEdge::Auto | DockEdge::Bottom => (cx, work.bottom - h - gap),
            DockEdge::Top => (cx, work.top + gap),
            DockEdge::Left => (work.left + gap, cy),
            DockEdge::Right => (work.right - w - gap, cy),
        };
    }

    fn bar_count(&self) -> usize {
        self.items.len().saturating_sub(if self.tray_expanded { self.tray_more.len() } else { 0 })
    }

    fn grid(&self, long: f32) -> (usize, usize) {
        let columns = (((long - 12.0) / 38.0) as usize).clamp(1, 6).min(self.tray_more.len().max(1));
        (columns, self.tray_more.len().div_ceil(columns))
    }

    fn zone(&self, long: f32) -> f32 {
        let tip = if self.vertical() { TIP_WIDTH + 8.0 } else { LABEL_ZONE };
        if !self.tray_expanded { return tip; }
        let (_, rows) = self.grid(long);
        tip + 20.0 + rows as f32 * 38.0
    }

    // Move icons inside a stable layered surface. Resize the HWND only once
    // when the last outgoing icon has left, not on every animation frame.
    fn arrange(&mut self) {
        let count = self.bar_count();
        let mut removed = 0.0;
        let mut cursor = 0.0;
        for i in 0..count {
            let item = &self.items[i];
            let width = self.positions[i].1;
            let gap = item.gap(i.checked_sub(1).map(|j| &self.items[j]));
            let presence = (item.motion.presence.value * 0.01).clamp(0.0, 1.0);
            removed += (width + gap) * (1.0 - presence);
            self.positions[i].0 = cursor + (gap + width * 0.5) * presence;
            cursor += (gap + width) * presence;
        }
        self.compact = if self.options.full_width { 0.0 } else { removed };
    }

    fn card(&self) -> Rect {
        let mut r = self.rail;
        if self.vertical() {
            if self.options.vertical_align != DockAlign::Start { r.y += self.compact * 0.5; }
            r.h = (r.h - self.compact).max(1.0);
        } else {
            r.x += self.compact * 0.5;
            r.w = (r.w - self.compact).max(1.0);
        }
        r
    }

    fn reach(&self) -> Rect {
        let r = self.card();
        match self.edge {
            DockEdge::Top => Rect::new(r.x, 0.0, r.w, r.bottom()),
            DockEdge::Left => Rect::new(0.0, r.y, r.right(), r.h),
            DockEdge::Right => Rect::new(r.x, r.y, self.size.0-r.x, r.h),
            _ => Rect::new(r.x, r.y, r.w, self.size.1-r.y),
        }
    }

    fn panel(&self) -> Rect {
        let card = self.card();
        let (cols, rows) = self.grid(if self.vertical() { card.h } else { card.w });
        let along = cols as f32 * 38.0 + 12.0;
        let anchor = self.items.iter().position(|item| item.button == Button::TrayOverflow)
            .map(|i| self.tile(i).center()).unwrap_or(card.center());
        let x = centered(anchor.x, along, self.size.0);
        let y = centered(anchor.y, along, self.size.1);
        let depth = rows as f32 * 38.0 + 12.0;
        match self.edge {
            DockEdge::Left => Rect::new(card.right() + 6.0, y, depth, along),
            DockEdge::Right => Rect::new(card.x - depth - 6.0, y, depth, along),
            DockEdge::Top => Rect::new(x, card.bottom() + 6.0, along, depth),
            _ => Rect::new(x, card.y - depth - 6.0, along, depth),
        }
    }

    fn tile(&self, i: usize) -> Rect {
        let card = self.card();
        let count = self.bar_count();
        let vertical = self.vertical();
        let long = if vertical { card.h } else { card.w };
        if i >= count {
            let p = self.panel();
            let (columns, _) = self.grid(long);
            let k = i - count;
            let (a, b) = (k % columns, k / columns);
            let (x, y) = if vertical { (b, a) } else { (a, b) };
            return Rect::new(p.x + 9.0 + x as f32 * 38.0, p.y + 9.0 + y as f32 * 38.0, 32.0, 32.0);
        }
        let (mid, width) = self.positions[i];
        let total = self.positions.last().map_or(0.0, |(p, w)| p + w / 2.0);
        let start = if vertical && self.options.vertical_align == DockAlign::Start { PAD } else { (long - total) / 2.0 };
        let along = start + mid + if vertical { card.y } else { card.x };
        let center = if vertical { poni_core::geom::Point::new(card.center().x, along) } else { poni_core::geom::Point::new(along, card.center().y) };
        let side = width.min(if vertical { card.w } else { card.h });
        Rect::from_center(center, side, side)
    }

    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let p = poni_core::geom::Point::new(x as f32 / self.scale(), y as f32 / self.scale());
        let count = if self.tray_open() { self.items.len() } else { self.bar_count() };
        (0..count).find(|&i| !self.items[i].motion.closing && (self.items[i].button != Button::Tray || self.items[i].tray.is_some()) && self.tile(i).contains(p))
    }

    fn start_index(&self) -> Option<usize> {
        self.items.iter().position(|it| it.button == Button::Start)
    }

    pub fn start_at(&self,x:i32,y:i32) -> bool {
        self.item_at(x,y).is_some_and(|i| self.items[i].button == Button::Start)
    }

    pub fn pressing_overflow(&self) -> bool {
        self.pressed.is_some_and(|i| self.items[i].button == Button::TrayOverflow)
    }

    pub fn begin_press(&mut self, x: i32, y: i32) {
        if self.tray_menu.is_some() { self.end_tray_menu(); }
        self.pressed = self.item_at(x, y);
        if self.tray_open() && !self.pressing_overflow()
            && !self.pressed.is_some_and(|i| self.items[i].button == Button::Tray)
            && !self.panel().contains(poni_core::geom::Point::new(x as f32 / self.scale(), y as f32 / self.scale())) {
            self.tray_reveal.set_target(0.0);
            self.end_tray_menu();
        }
        if self.pressed != self.hover || !self.pressed.is_some_and(|i| self.items[i].windows.len() > 1) {
            self.preview = None;
        }
        unsafe { let _ = KillTimer(self.hwnd, 2); }
        self.press_origin = (x, y);
        self.drag_target = None;
        // The chevron has a fixed size. Draw it once with the new direction
        // on the presentation clock instead of repainting twice per click.
        if let Some(i) = self.pressed.filter(|_| !self.pressing_overflow()) {
            self.items[i].motion.press.set(true, false, self.reduce_motion);
            if self.reduce_motion { self.paint(); }
        }
    }

    pub fn drag(&mut self, x: i32, y: i32) {
        let Some(from) = self.pressed else { return };
        // Slight movement within a group or tray icon is still a click.
        // Once dragging, returning to the source cancels the reorder.
        if self.drag_target.is_none() && (self.items[from].windows.len() > 1 || self.items[from].button == Button::Tray)
            && self.item_at(x, y) == Some(from) {
            return;
        }
        if self.drag_target.is_none() && (x - self.press_origin.0).abs().max((y - self.press_origin.1).abs()) < unsafe { GetSystemMetrics(SM_CXDRAG) }.max(3) {
            return;
        }
        self.preview = None;
        let source = &self.items[from];
        let p = poni_core::geom::Point::new(x as f32 / self.scale(), y as f32 / self.scale());
        let over_grid = self.tray_expanded && self.panel().contains(p);
        let over_bar = self.card().contains(p);
        let target = (0..self.items.len()).filter(|&i| {
            let item = &self.items[i];
            match source.button {
                Button::App => over_bar && !item.motion.closing && item.button == Button::App && item.pinned == source.pinned,
                Button::Tray if over_grid => i >= self.bar_count(),
                Button::Tray => over_bar && i < self.bar_count() && matches!(item.button, Button::Tray | Button::TrayOverflow) && self.tile(i).contains(p),
                _ => false,
            }
        }).min_by_key(|&i| {
            let c = self.tile(i).center();
            ((p.x - c.x).powi(2) + (p.y - c.y).powi(2)) as u32
        });
        if self.drag_target != target || target.is_some() {
            self.drag_target = target;
            self.drag_point = target.map(|_| p);
            self.drag_dirty = true;
        }
    }

    pub fn finish_press(&mut self, x: i32, y: i32) -> Action {
        self.drag(x, y);
        let Some(from) = self.pressed.take() else { return Action::None };
        let target = self.drag_target.take();
        self.drag_point = None;
        self.drag_dirty = false;
        let clicked = target.is_none() && self.item_at(x, y) == Some(from);
        if self.items[from].button == Button::TrayOverflow && clicked {
            return self.open(from);
        }
        self.items[from].motion.press.set(false, clicked, self.reduce_motion);
        if clicked && self.items[from].button == Button::Desktop {
            let action = self.open(from);
            self.paint();
            return action;
        }
        self.paint();
        if let Some(to) = target {
            if from != to { return self.reorder(from, to); }
        } else if clicked {
            if self.items[from].windows.len() > 1 && !unsafe {
                use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
                GetKeyState(VK_CONTROL.0 as i32) < 0
            } {
                // Click always offers a window picker, even with hover previews off.
                self.hover = Some(from);
                self.open_preview(None);
                if self.preview.is_some() { return Action::None; }
            }
            self.preview = None;
            return self.open(from);
        }
        Action::None
    }

    pub fn cancel_press(&mut self) {
        if let Some(i) = self.pressed.take() {
            self.items[i].motion.press.set(false, false, self.reduce_motion);
        }
        self.drag_target = None;
        self.drag_point = None;
        self.drag_dirty = false;
        self.paint();
    }

    fn reset_lens(&mut self) {
        self.cat.wiggle = 0.0;
        self.rim_height.snap(0.0);
        self.rim_x.snap(self.rim_x.target);
        for item in &mut self.items {
            item.motion.zoom = Default::default();
            item.motion.hot.snap(0.0);
        }
    }

    pub fn aim(&mut self, x: i32, y: i32, hover: Option<usize>) {
        if self.hover != hover && self.options.start_cat && !self.cat.game && !self.cat.playing
            && hover.is_some_and(|i| self.items[i].button == Button::Start) && self.cat.wiggle == 0.0 {
            self.cat.wiggle = f32::EPSILON;
        }
        self.hover = hover;
        let vertical = self.vertical();
        let s = self.scale();
        let p = poni_core::geom::Point::new(x as f32 / s, y as f32 / s);
        let along = if vertical { p.y } else { p.x };
        let over_bar = self.options.zoom && self.card().contains(p) && !self.tray_expanded;
        let bar_count = self.bar_count();
        if over_bar {
            if !self.items.iter().any(|it| it.motion.zoom.value != 0.0) { self.rim_x.snap(along); }
            self.rim_x.set_target(along);
        }
        self.rim_height.set_target(if over_bar && !vertical { 0.48 } else { 0.0 });
        for (i,it) in self.items.iter_mut().enumerate() {
            it.motion.hot.set_target(if Some(i) == hover { 100.0 } else { 0.0 });
            it.motion.zoom.over = over_bar && i < bar_count && !it.motion.closing;
        }
    }

    // Sample the entire strip from one smoothed center once per frame.
    // Independent delayed scales used to leave a trail of compressed icons.
    fn sample_lens(&mut self) {
        let vertical = self.vertical();
        let bar_count = self.bar_count();
        let along = self.rim_x.value;
        let cross = self.rail.w.min(self.rail.h);
        for i in 0..self.items.len() {
            let z = if i < bar_count && self.items[i].motion.zoom.over {
                let point = self.tile(i).center();
                let center = if vertical { point.y } else { point.x };
                let half = Self::icon_base(self.options.icon_scale as f32, self.tile(i).w) * 0.5;
                let cap = ((cross * 0.5 - 5.5) / half - 1.0).max(0.0);
                lens(along - center, self.positions[i].1 + GAP).min(cap)
            } else { 0.0 };
            let motion = &mut self.items[i].motion;
            motion.zoom.aim(z, motion.zoom.over);
        }
    }

    pub fn hover_changed(&mut self, hover: Option<usize>, animate: bool) -> bool {
        let s = self.scale();
        if let Some(i) = hover {
            let center = self.tile(i).center();
            self.aim((center.x*s).round() as i32, (center.y*s).round() as i32, hover);
        } else {
            self.aim(-1, -1, None);
        }
        if !animate { self.animate_hover(false); }
        self.moving()
    }

    pub fn moving(&self) -> bool {
        self.drag_dirty || (!self.tray_reveal.is_settled() && (self.tray_expanded || self.pressed.is_none()))
            || self.cat.wiggle > 0.0 || !self.rim_x.is_settled() || !self.rim_height.is_settled() || !self.slide.is_settled() || self.items.iter().any(|i| i.motion.moving() || (i.motion.closing && self.pressed.is_none()))
    }

    pub fn animate_hover(&mut self, watched: bool) -> bool {
        self.animate_at(watched, crate::clock::mono(), 1.0 / 60.0)
    }

    pub fn tray_expanded(&self) -> bool { self.tray_expanded }

    // This non-activating popup should not take focus from another app.
    // Leave Escape to the application's menu until control returns to the grid.
    fn sync_escape(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_ESCAPE};
        let active = self.tray_open() && self.tray_menu.is_none() && !self.hidden && !cfg!(test);
        if active != self.tray_escape {
            unsafe {
                if active {
                    self.tray_escape = RegisterHotKey(self.hwnd, 1, MOD_NOREPEAT, VK_ESCAPE.0 as u32).is_ok();
                } else {
                    let _ = UnregisterHotKey(self.hwnd, 1);
                    self.tray_escape = false;
                }
            }
        }
    }

    pub fn dismiss_tray(&mut self) {
        if self.pressed.is_some() { self.cancel_press(); }
        self.tray_reveal.set_target(0.0);
        self.end_tray_menu();
    }

    fn end_tray_menu(&mut self) {
        if self.tray_menu.take().is_some() {
            unsafe { let _ = KillTimer(self.hwnd, TRAY_MENU_TIMER); }
        }
        self.sync_escape();
    }

    pub fn check_tray_menu(&mut self, allow_hover: bool) {
        let Some((owner, previous)) = self.tray_menu else { return };
        if allow_hover && crate::dock_tray::click::menu_active(owner, previous) { return; }
        self.end_tray_menu();
        self.close_preview_if_outside(allow_hover);
    }

    fn tray_open(&self) -> bool {
        self.tray_reveal.target > 0.0
    }

    // The arrow follows the requested state, even while the grid is fading out.
    fn tray_arrow_tip(&self) -> (f32, f32) {
        let d = if self.tray_open() { 3.0 } else { -3.0 };
        match self.edge {
            DockEdge::Left => (-d, 0.0),
            DockEdge::Right => (d, 0.0),
            DockEdge::Top => (0.0, -d),
            _ => (0.0, d),
        }
    }

    // The grid is always the tail of the item list. A toggle doesn't need
    // to enumerate windows, resolve shortcuts, or rebuild the task buttons.
    fn set_tray_layout(&mut self, expanded: bool) {
        debug_assert!(self.pressed.is_none() && expanded != self.tray_expanded);
        if expanded {
            if self.tray_cache.is_empty() {
                self.items.extend(self.tray_more.iter().map(|icon| Item::cell(icon, &[])));
            } else {
                self.items.append(&mut self.tray_cache);
            }
        } else {
            let bar = self.bar_count();
            self.hover = self.hover.filter(|&i| i < bar);
            self.tray_cache.extend(self.items.drain(bar..));
            for item in &mut self.tray_cache { item.motion = Motion::default(); }
        }
        self.tray_expanded = expanded;
        self.layout();
        if self.tracking && !self.tucked && self.menu.is_none() {
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_ok() {
                let (x, y) = (p.x - self.at.0, p.y - self.at.1);
                self.aim(x, y, self.item_at(x, y));
            }
        }
    }

    fn tray_close_ready(&self) -> bool {
        self.tray_expanded && self.pressed.is_none() && self.tray_reveal.target == 0.0 && self.tray_reveal.is_settled()
    }

    pub fn animate_at(&mut self, watched: bool, now: f64, period: f64) -> bool {
        // Multiple releases between frames produce just one destination.
        if self.tray_open() && !self.tray_expanded && self.pressed.is_none() {
            self.set_tray_layout(true);
        } else if self.tray_close_ready() {
            self.set_tray_layout(false);
            self.paint();
        }
        if !self.moving() { self.last_tick = None; return false; }
        let speed = match self.options.speed {
            DockSpeed::Slow => 0.76,
            DockSpeed::Normal => 1.0,
            DockSpeed::Fast => 1.38,
        };
        let dt = self.last_tick.replace(now).map_or(period, |last| now - last)
            .clamp(0.0, 0.05) as f32 * speed;
        // Measure the affected span before stepping. The final frame still
        // has to erase the previous spring position, even when now settled.
        let span = if !std::mem::take(&mut self.drag_dirty) && self.rim_x.is_settled() && self.rim_height.is_settled() && self.slide.is_settled() && !self.tucked && !self.tray_expanded && !self.hidden {
            let shifting = self.items.iter().any(|it| !it.motion.zoom.is_settled());
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            let vertical = self.vertical();
            for (i, item) in self.items.iter().enumerate() {
                if item.motion.moving() || shifting || (item.button == Button::Start && (self.cat_dirty || self.cat.wiggle > 0.0)) {
                    let tile = self.tile(i);
                    let center = if vertical { tile.center().y } else { tile.center().x };
                    let margin = if !vertical && (item.motion.hop > 0.0 || !item.motion.hot.is_settled() || shifting) { TIP_WIDTH * 0.5 + 2.0 }
                        else { tile.w * 0.5 + if vertical { 17.0 } else { 4.0 } };
                    lo = lo.min(center - margin);
                    hi = hi.max(center + margin);
                }
            }
            (hi > lo).then_some((lo,hi))
        } else { None };
        let animate = watched && !self.hidden;
        if self.tray_expanded {
            if animate { self.tray_reveal.step_tray(dt); }
            else { self.tray_reveal.snap(self.tray_reveal.target); }
        }
        for spring in [&mut self.rim_x, &mut self.rim_height] {
            if animate { spring.step(dt); } else { spring.snap(spring.target); }
        }
        if self.cat.wiggle > 0.0 {
            self.cat.wiggle += dt;
            if !animate || self.tucked || self.cat.wiggle >= 0.44 { self.cat.wiggle = 0.0; }
        }
        self.sample_lens();
        if animate { self.slide.step(dt); } else { self.slide.snap(self.slide.target); }
        let mut rearrange = false;
        let mut remove = false;
        for item in &mut self.items {
            let m = &mut item.motion;
            rearrange |= !m.presence.is_settled();
            m.advance(dt, animate && !self.tucked);
            remove |= m.closing && m.presence.is_settled();
        }
        if remove && self.pressed.is_none() {
            self.hover = self.hover.map(|i| self.items[..i].iter().filter(|it| !(it.motion.closing && it.motion.presence.is_settled())).count());
            self.items.retain(|it| !(it.motion.closing && it.motion.presence.is_settled()));
            self.hover = self.hover.filter(|&i| i < self.items.len());
            self.layout();
        } else if rearrange {
            self.arrange();
        }
        if self.tray_close_ready() {
            self.set_tray_layout(false);
        }
        self.render(false, if remove || rearrange { None } else { span });
        let again = self.moving();
        if !again { self.last_tick = None; }
        again
    }

    pub fn show_preview(&mut self) {
        if self.options.previews { self.open_preview(None); }
    }

    fn open_preview(&mut self, previous: Option<crate::dock_preview::Preview>) {
        if self.preview.is_some() || self.menu.is_some() || self.hidden || self.tucked || self.pressed.is_some() {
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
        let from = previous.as_ref().map(|p| p.bounds);
        self.preview = crate::dock_preview::Preview::new(&item.windows, anchor, self.work, self.edge, self.dpi, previous)
            .ok()
            .flatten();
        if let Some(preview) = &mut self.preview {
            preview.theme(self.surface, self.accent);
            preview.prepare(item.icon.clone(), self.edge, from);
            self.paint();
        }
    }

    pub fn close_preview_if_outside(&mut self, allow_hover: bool) {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            self.check_pointer(p, allow_hover);
        }
    }

    fn check_pointer(&mut self, p: POINT, allow_hover: bool) {
        if self.menu.is_some() { return; }
        let contains = |r: RECT| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
        let over_card = self.reach().contains(poni_core::geom::Point::new(
            (p.x - self.at.0) as f32 / self.scale(), (p.y - self.at.1) as f32 / self.scale(),
        ));
        let over_panel = self.tray_expanded && self.panel().contains(poni_core::geom::Point::new(
            (p.x - self.at.0) as f32 / self.scale(), (p.y - self.at.1) as f32 / self.scale(),
        ));
        if self.pressed.is_some() || self.preview.as_ref().is_some_and(|preview| contains(preview.bounds)) { return; }
        if !over_card && !over_panel {
            self.preview = None;
            self.tracking = false;
            if !self.auto_hide { self.hover_changed(None, true); }
            self.pointer_left();
        } else if let Some(i) = self.item_at(p.x - self.at.0, p.y - self.at.1) {
            if self.preview.is_some() && self.hover != Some(i) {
                let from = self.preview.take();
                self.hover_changed(Some(i), allow_hover);
                if allow_hover && self.options.previews { self.open_preview(from); }
            }
        } else if self.hover.is_some() {
            self.preview = None;
            self.hover_changed(None, true);
        }
    }

    pub fn update_clock(&mut self) {
        if !self.items.iter().any(|item| item.button == Button::Clock) {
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

    pub fn refresh_effects(&mut self) {
        self.reduce_motion = crate::settings_host::animations_off();
        if let Some(glass) = &mut self.glass { glass.refresh_effects(); }
        if let Some(menu) = &mut self.menu { menu.refresh_effects(); }
    }

    pub fn update_theme(&mut self, accent: Color, theme: Theme, light: bool) {
        let (surface, season, accent) = if self.options.follow_theme {
            let surface = crate::dock_glass::Surface::themed(theme, light);
            (surface, Season::of(theme), surface.look().accent.unwrap_or(accent))
        } else {
            (Default::default(), Season::None, Color::hex(0xF4A7BC))
        };
        if self.accent != accent || self.surface != surface || self.season != season {
            self.season = season;
            self.accent = accent;
            self.surface = surface;
            if let Some(p) = &mut self.preview { p.theme(surface, accent); }
            if let Some(menu) = &mut self.menu {
                menu.update_theme(accent, season, surface, self.glass.as_ref());
            }
            self.paint();
        }
    }

    pub fn update_status(&mut self, volume: crate::state::VolumeState, power: crate::state::PowerState) {
        if self.volume == volume && self.power == power {
            return;
        }
        // A volume drag changes the level every frame, but the taskbar
        // draws only the mute/low/high glyph.
        let repaint = self.power != power || volume_icon(self.volume) != volume_icon(volume);
        let resize = self.power.has_battery != power.has_battery;
        self.volume = volume;
        self.power = power;
        if resize {
            self.refresh();
        } else if repaint {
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
        self.items.iter().any(|i| i.button == Button::Network) && self.options.net_speed && !self.hidden && !self.tucked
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
            .filter(|(_, item)| item.button == Button::App && !item.motion.closing)
            .nth(number)
            .map(|(i, _)| i);
        if let Some(i) = index {
            if new_window {
                self.items[i].motion.hop = f32::EPSILON;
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

    pub fn hidden(&self) -> bool { self.hidden }

    pub fn set_hidden(&mut self, hidden: bool) {
        if hidden == self.hidden {
            return;
        }
        self.hidden = hidden;
        if hidden {
            // A fullscreen or lock transition can interrupt a press. Hiding
            // a window alone doesn't cancel a pending reorder or mouse capture.
            self.dismiss_tray();
            unsafe {
                if GetCapture() == self.hwnd { let _ = ReleaseCapture(); }
                let _ = KillTimer(self.hwnd, 2);
                let _ = KillTimer(self.hwnd, 3);
            }
            self.menu = None;
            self.tracking = false;
            self.hover = None;
            self.reset_lens();
            self.tucked = self.auto_hide;
            self.slide.snap(if self.tucked { 100.0 } else { 0.0 });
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

    pub fn sync_tray_order(&mut self, order: &[String], pins: &[String], slots: &[String]) {
        self.options.tray_order = order.to_vec();
        self.options.tray_pins = pins.to_vec();
        self.options.tray_slots = slots.to_vec();
    }

    pub fn open_slots(&self) -> Option<&[String]> {
        self.tray_open().then_some(&self.options.tray_slots)
    }

    pub fn update_bin(&mut self, bin:&dock_bin::Bin) {
        self.bin_full = bin.full;
        self.bin_icon = bin.image.clone();
        if let Some(menu) = &mut self.menu { menu.bin_changed(bin.full); }
        if let Some(item)=self.items.iter_mut().find(|it|it.button==Button::Trash) {
            item.icon=self.bin_icon.clone();
            self.paint();
        }
    }

    fn tray_enabled(&self) -> bool {
        let primary = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary).handle == self.monitor.handle;
        match self.options.tray {
            DockTray::None => false,
            DockTray::Primary => primary,
            DockTray::All => true,
        }
    }

    pub fn update_tray(&mut self, icons: &[crate::dock_tray::host::Icon]) {
        self.tray_update_pending = self.pressed.is_some();
        if self.tray_update_pending { return; }
        self.tray_cache.clear();
        self.tray_available = self.tray_enabled();
        if self.tray_available {
            use crate::dock_tray::{grid_icons, in_order, order_key, split_icons};
            let (shown, more) = split_icons(icons, |icon| self.options.tray_pins.contains(&order_key(icon)));
            self.tray_shown = in_order(shown, &self.options.tray_order);
            let mut slots = self.options.tray_slots.clone();
            self.tray_more = grid_icons(in_order(more, &self.options.tray_order), &mut slots);
            // Don't save a partial snapshot while apps are still starting.
            if self.tray_open() { self.options.tray_slots = slots; }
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

    fn tray_click(&mut self, i: usize, click: crate::dock_tray::click::TrayClick) -> Action {
        use crate::dock_tray::click::{post_click, TrayClick};
        if let Some(icon) = self.items.get(i).and_then(|item| item.tray.as_ref()) {
            let t = self.tile(i).center();
            let s = self.scale();
            if let Some(uri) = crate::dock_tray::sign_page(icon.id) {
                let _ = std::process::Command::new("explorer.exe").arg(uri).spawn();
            } else if icon.callback == 0 {
                return Action::CheckTray;
            } else {
                let context = click == TrayClick::Right && i >= self.bar_count() && self.tray_open();
                let previous = context.then(|| unsafe { GetForegroundWindow() });
                let anchor = (self.at.0 + (t.x * s) as i32, self.at.1 + (t.y * s) as i32);
                let posted = post_click(icon, click, anchor);
                if let Some(previous) = previous.filter(|_| posted) {
                    // The callback is asynchronous. Give the app time to open its menu,
                    // then check only while it owns Escape and the pointer can leave the grid.
                    if unsafe { SetTimer(self.hwnd, TRAY_MENU_TIMER, 300, None) } != 0 {
                        let owner = HWND(crate::dock_tray::wide_handle(icon.hwnd) as *mut _);
                        self.tray_menu = Some((owner, previous));
                        self.sync_escape();
                        self.hover_changed(None, true);
                    }
                    return Action::None;
                }
            }
            self.dismiss_tray();
        }
        Action::None
    }

    pub fn open(&mut self, i: usize) -> Action {
        let Some(item) = self.items.get_mut(i) else { return Action::None };
        if item.motion.closing { return Action::None; }
        match item.button {
            Button::Tray => return self.tray_click(i, crate::dock_tray::click::TrayClick::Left),
            Button::TrayOverflow => {
                if !self.tray_more.is_empty() {
                    if !self.tray_open() {
                        let icons = std::mem::take(&mut self.tray_more).into_iter().flatten().collect();
                        self.tray_more = crate::dock_tray::grid_icons(icons, &mut self.options.tray_slots);
                    }
                    self.tray_reveal.set_target(100.0 - self.tray_reveal.target);
                    self.end_tray_menu();
                    return Action::ToggleTray;
                }
                return Action::CheckTray;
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
            Button::Desktop => {
                self.auto_hide = false;
                self.slide_to(false);
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, VIRTUAL_KEY,
                };
                let key = |vk, flags| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
                };
                let d = VIRTUAL_KEY(u16::from(b'D'));
                let down = KEYBD_EVENT_FLAGS(0);
                let chord = [key(VK_LWIN, down), key(d, down), key(d, KEYEVENTF_KEYUP), key(VK_LWIN, KEYEVENTF_KEYUP)];
                unsafe { SendInput(&chord, std::mem::size_of::<INPUT>() as i32); }
            }
            Button::Clock => return Action::Today,
            Button::Trash => dock_bin::open(),
            Button::Start => return self.launcher(i),
            Button::App => {
                let active = unsafe { GetForegroundWindow() };
                let valid: Vec<_> = item.windows.iter().copied().filter(|h| unsafe { IsWindow(*h).as_bool() }).collect();
                if valid.is_empty() {
                    item.motion.hop = f32::EPSILON;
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
        if let Some(source) = &from.tray {
            use crate::dock_tray::order_key;
            let key = order_key(source);
            if crate::dock_tray::windows_sign(source.id) == Some(crate::dock_tray::Sign::Privacy) {
                return Action::None;
            }
            let pin = to_index < self.bar_count() && (to.button != Button::TrayOverflow || from_index >= self.bar_count());
            let mut pins = self.options.tray_pins.clone();
            pins.retain(|k| k != &key);
            if pin { pins.push(key.clone()); }
            let mut order = self.options.tray_order.clone();
            for icon in self.tray_shown.iter().chain(self.tray_more.iter().flatten()) {
                let entry = order_key(icon);
                if !order.contains(&entry) { order.push(entry); }
            }
            if let Some(dest) = &to.tray {
                if let Some(index) = order.iter().position(|k| k == &order_key(dest)) {
                    order.retain(|k| k != &key);
                    order.insert(index.min(order.len()), key);
                }
            }
            let mut slots = self.options.tray_slots.clone();
            let bar = self.bar_count();
            if from_index >= bar && from_index - bar < slots.len() {
                let index = from_index - bar;
                if !pin && to.tray.is_none() && to_index >= bar && to_index - bar < slots.len() {
                    slots.swap(index, to_index - bar);
                    return Action::TrayOrder(order, pins, slots);
                }
                slots.remove(index);
            }
            if !pin {
                let index = to_index.checked_sub(bar).unwrap_or(slots.len()).min(slots.len());
                slots.insert(index, order_key(source));
            }
            return Action::TrayOrder(order, pins, slots);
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

    // Fullscreen hides the bar, but Win still belongs to this monitor's Start.
    // The app suspends the hook and rejects queued taps on lock or display off.
    pub fn can_start(&self) -> bool { self.options.start }

    pub fn toggle_start(&mut self) -> Action {
        let Some(i) = self.start_index() else { return Action::None };
        self.launcher(i)
    }

    fn launcher(&mut self, i: usize) -> Action {
        if let Some(menu) = self.menu.as_mut().filter(|m| m.is_start()) {
            menu.toggle();
            return Action::None;
        }
        self.menu = None;
        // prepare_menu paints the revealed bar once, before creating its popup.
        let was_hidden = self.hidden;
        self.hidden = false;
        self.prepare_menu();
        self.menu = dock_menu::Menu::start(self,i).map_err(|e| crate::pwarn!("Start: {e}")).ok();
        if self.menu.is_none() {
            self.set_hidden(was_hidden);
            Self::win_key(None);
            return Action::None;
        }
        Action::LoadStart
    }

    fn prepare_menu(&mut self) {
        self.reveal();
        self.preview = None;
        self.hover = None;
        self.reset_lens();
        self.tray_reveal.snap(0.0);
        self.end_tray_menu();
        if self.tray_close_ready() { self.set_tray_layout(false); }
        self.slide.snap(0.0);
        unsafe { let _ = KillTimer(self.hwnd, 2); }
        self.paint();
    }

    pub fn menu_at(&mut self, x: i32, y: i32) -> Action {
        let hit = self.item_at(x, y);
        if hit.is_none() && self.tray_expanded && self.panel().contains(poni_core::geom::Point::new(
            x as f32 / self.scale(), y as f32 / self.scale(),
        )) {
            return Action::None;
        }
        self.menu(hit)
    }

    pub fn menu(&mut self, i: Option<usize>) -> Action {

        if let Some(i) = i.filter(|i| self.items.get(*i).is_some_and(|item| item.button == Button::Tray)) {
            return self.tray_click(i, crate::dock_tray::click::TrayClick::Right);
        }
        self.prepare_menu();
        self.menu = dock_menu::Menu::new(self, i).map_err(|e| crate::pwarn!("taskbar menu: {e}")).ok();
        Action::None
    }

    pub fn update_cat(&mut self, game: bool, playing: bool, night: bool) {
        if !self.options.start || !self.options.start_cat { return; }
        let playing = playing && !game;
        if (game, playing, night) == (self.cat.game, self.cat.playing, self.cat.night) { return; }
        self.cat = Cat { game, playing, night, now: crate::clock::mono(), ..Default::default() };
        if !self.hidden && !self.tucked { self.paint(); }
    }

    pub fn music_tick(&mut self, now: f64) -> bool {
        if self.hidden || self.tucked || !self.cat.playing || self.items.is_empty() { return false; }
        // The small mascot follows the same beat as the island. Only redraw
        // the Start tile between larger transitions, at most 30 times a second.
        if now - self.cat.now >= 1.0 / 30.0 - 0.001 {
            self.cat.now = now;
            self.cat.notes.step(now, true);
            self.cat_dirty = true;
            if !self.moving() { self.render(true, None); }
        }
        true
    }

    pub fn paint(&mut self) { self.render(false, None); }

    fn icon_base(scale: f32, side: f32) -> f32 {
        (side * 0.68 * scale.clamp(100.0, 150.0) / 100.0).min(side - 1.0).max(1.0)
    }

    // Apply Lucent's fixed-width strip only to paint coordinates. Hit tests use
    // resting positions so displaced neighbours cannot steal the pointer.
    fn magnify(&self, tiles: &mut [Rect]) -> f32 {
        let vertical = self.vertical();
        let mut width = 0.0;
        let mut growth = 0.0;
        let count = self.bar_count().min(tiles.len());
        let tiles = &mut tiles[..count];
        for (t, it) in tiles.iter().zip(&self.items) {
                width += t.w;
                growth += t.w * it.motion.zoom.value;
        }
        let trim = growth.max(0.0) / width.max(1.0);
        let mut offset = 0.0;
        for (t, it) in tiles.iter().zip(&self.items) {
            let start = if vertical { t.y } else { t.x };
            offset -= (self.rim_x.value - start).clamp(0.0,t.w) * (it.motion.zoom.value - trim);
        }
        offset = offset.clamp(0.0, (-growth).max(0.0));
        for (t, it) in tiles.iter_mut().zip(&self.items) {
            let delta = t.w * (it.motion.zoom.value - trim);
            let shift = offset + delta * 0.5;
            if vertical { t.y += shift; } else { t.x += shift; }
            offset += delta;
        }
        trim
    }

    // Preview the same insertion the drop will commit, leaving hit tests
    // on the original cells. A vacant destination is a swap, not a shift.
    fn preview_drag(&self, tiles: &mut [Rect]) -> Option<(usize, Rect, Rect)> {
        let (from, to, p) = (self.pressed?, self.drag_target?, self.drag_point?);
        let dest = *tiles.get(to)?;
        let src = *tiles.get(from)?;
        let bar = self.bar_count();
        if (from < bar) == (to < bar) && self.items[from].button == self.items[to].button
            && (self.items[to].button != Button::Tray || self.items[to].tray.is_some()) {
            if from < to { tiles[from..=to].rotate_right(1); }
            if from > to { tiles[to..=from].rotate_left(1); }
        }
        let side = if self.items[from].button == Button::Tray { 20.0 } else { src.w * 0.76 };
        Some((from, dest, Rect::from_center(p, side, side)))
    }

    fn render(&mut self, cat_only: bool, span: Option<(f32, f32)>) {
        self.cat_dirty = false;
        if self.hidden {
            return;
        }
        let s = self.scale();
        if self.tucked && self.slide.is_settled() {
            if let Some(glass) = &mut self.glass {
                glass.hide();
            }
            let card = self.card();
            let (w, h) = if self.vertical() { (3, (card.h*s).ceil() as i32) } else { ((card.w*s).ceil() as i32, 3) };
            let x = self.at.0 + (card.x*s).round() as i32;
            let y = self.at.1 + (card.y*s).round() as i32;
            let at = match self.edge {
                DockEdge::Auto | DockEdge::Bottom => (x, self.work.bottom - h),
                DockEdge::Top => (x, self.work.top),
                DockEdge::Left => (self.work.left, y),
                DockEdge::Right => (self.work.right - w, y),
            };
            if self.gfx.set_surface(w, h).is_ok() {
                if let Ok(mut c) = self.gfx.begin(RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                }) {
                    c.fill_rrect(Rect::new(0.0, 0.0, w as f32 / s, h as f32 / s), 0.0, Color::hex(0).with_alpha(1.0/255.0));
                }
                let _ = self.gfx.end();
                let _ = self.gfx.present(at.0, at.1);
                unsafe {
                    if !cfg!(test) && !IsWindowVisible(self.hwnd).as_bool() {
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
        self.gfx.set_look(self.surface.look());
        let full = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let card = self.card();
        let radius = if self.options.floating { (card.w.min(card.h) * 0.36).min(22.0) } else { 8.0 };
        let reach = self.reach();
        let vertical = self.vertical();
        let progress = self.slide.value * 0.01;
        let scale = 1.0 - 0.06 * progress;
        let travel = 1.1 * progress * if vertical { reach.w } else { reach.h };
        let (dx, dy) = match self.edge {
            DockEdge::Left => (-travel, 0.0),
            DockEdge::Right => (travel, 0.0),
            DockEdge::Top => (0.0, -travel),
            _ => (0.0, travel),
        };
        if let Some(glass) = &mut self.glass {
            // Use the same translation and scale as the painted surface.
            // Only the moving rim can dip below the card edge.
            let inset = if self.rim_height.value > 0.001 && !vertical { 3.0 } else { 0.0 };
            let card = card.inset(card.w * (1.0-scale)*0.5 + inset*scale,
                                  card.h * (1.0-scale)*0.5 + inset*scale).offset(dx,dy);
            let rect = RECT {
                left: self.at.0 + (card.x * s).round() as i32,
                top: self.at.1 + (card.y * s).round() as i32,
                right: self.at.0 + (card.right() * s).round() as i32,
                bottom: self.at.1 + (card.bottom() * s).round() as i32,
            };
            if glass.show(self.hwnd, rect, self.work, ((radius-inset) * scale * s).round() as i32).is_err() {
                self.glass = None;
            }
        }
        let cat_only = cat_only && !self.items.iter().any(|it| it.motion.zoom.value != 0.0);
        let first = if cat_only { self.start_index().unwrap_or(0) } else { 0 };
        let tile_count = if cat_only { first+1 } else { self.items.len() };
        let mut tiles = std::mem::take(&mut self.tile_cache);
        tiles.clear();
        tiles.extend((0..tile_count).map(|i| self.tile(i)));
        let trim = if self.drag_target.is_some() { 0.0 } else { self.magnify(&mut tiles) };
        let drag = self.preview_drag(&mut tiles);
        let dirty = if cat_only {
            let t = tiles[first];
            RECT { left: (t.x*s).floor() as i32, top: (t.y*s).floor() as i32, right: (t.right()*s).ceil() as i32, bottom: (t.bottom()*s).ceil() as i32 }
        } else if let Some((lo,hi)) = span {
            let a = ((lo*s).floor() as i32).max(0);
            let b = (hi*s).ceil() as i32;
            if self.vertical() { RECT { top: a, bottom: b.min(h), ..full } }
            else { RECT { left: a, right: b.min(w), ..full } }
        } else { full };
        let panel = self.tray_expanded.then(|| self.panel());
        let (tip_x, tip_y) = self.tray_arrow_tip();
        let bar_count = self.bar_count();
        if let Ok(mut c) = self.gfx.begin(dirty) {
            if dirty != full { c.clip(Rect::new(dirty.left as f32/s, dirty.top as f32/s, (dirty.right-dirty.left) as f32/s, (dirty.bottom-dirty.top) as f32/s)); }
            if self.auto_hide {
                // Keep the screen edge reachable throughout the reveal and its floating gap.
                let hit = if self.tucked {
                    // Match the settled three-pixel strip during a reversal.
                    let px = 3.0 / s;
                    match self.edge {
                        DockEdge::Left => Rect::new(reach.x, reach.y, px, reach.h),
                        DockEdge::Right => Rect::new(reach.right()-px, reach.y, px, reach.h),
                        DockEdge::Top => Rect::new(reach.x, reach.y, reach.w, px),
                        _ => Rect::new(reach.x, reach.bottom()-px, reach.w, px),
                    }
                } else { reach };
                // Alpha one keeps layered-window pointer input at the edge.
                c.fill_rect(hit, Color::hex(0).with_alpha(1.0/255.0));
            }
            if !self.slide.is_settled() {
                c.translate(dx, dy);
                c.scale_about(card.center(), scale);
            }
            let base = if self.options.follow_theme { self.accent } else { Color::hex(0x14151C) };
            let background = self.surface.background(base);
            let fill = self.surface.tint(base, self.options.opacity, false, self.glass.is_some());
            if self.rim_height.value > 0.001 && !vertical {
                use poni_core::svgpath::Seg::*;
                let rect = card;
                let sigma = (self.tile * 0.6).max(4.0);
                let left = rect.x + radius;
                let right = (rect.right() - radius).max(left);
                let center = self.rim_x.value.clamp(left,right);
                let start = (center - 6.0*sigma).max(left);
                let end = (center + 6.0*sigma).min(right);
                let top_dock = self.edge == DockEdge::Top;
                let y = |depth| if top_dock { rect.bottom()-depth } else { rect.y+depth };
                let mut path = [Close; 75];
                path[0] = MoveTo(left,y(0.0));
                let height = |x: f32| {
                    let u = (x-center)/sigma;
                    let taper = ((x-left).min(right-x)/radius.max(1.0)).clamp(0.0,1.0);
                    let lift = 13.71*(-0.5*u*u).exp() - 5.21*(-0.125*u*u).exp();
                    y(-self.rim_height.value*lift*taper*taper*(3.0-2.0*taper))
                };
                path[1] = LineTo(start,height(start));
                let spacing = (end-start)/64.0;
                let mut old_y = height(start);
                let mut old_slope = 0.0;
                for (i,seg) in path[2..66].iter_mut().enumerate() {
                    let x = start + spacing * (i+1) as f32;
                    let new_y = height(x);
                    let slope = if i == 63 { 0.0 } else { (height(x+0.25)-height(x-0.25))*2.0 };
                    let third = spacing / 3.0;
                    *seg = CubicTo(x-2.0*third,old_y+third*old_slope,x-third,new_y-third*slope,x,new_y);
                    old_y = new_y;
                    old_slope = slope;
                }
                let arc = |x,depth| ArcTo(radius,radius,0.0,false,!top_dock,x,y(depth));
                path[66..75].copy_from_slice(&[
                    LineTo(right,y(0.0)), arc(rect.right(),radius),
                    LineTo(rect.right(),y(rect.h-radius)), arc(right,rect.h),
                    LineTo(left,y(rect.h)), arc(rect.x,rect.h-radius),
                    LineTo(rect.x,y(radius)), arc(left,0.0), Close,
                ]);
                c.path(&path, Some(fill), None);
                if !top_dock {
                    self.season.cap(&mut c, card, radius, height);
                }
            } else {
                c.fill_rrect(card, radius, fill);
            }
            if vertical || self.edge == DockEdge::Top || self.rim_height.value <= 0.001 {
                self.season.cap(&mut c, card, radius, |_| card.y);
            }
            let reveal = (self.tray_reveal.value * 0.01).clamp(0.0, 1.0);
            let drift = (1.0 - reveal) * 9.0;
            let (tx, ty) = match self.edge {
                DockEdge::Left => (-drift, 0.0), DockEdge::Right => (drift, 0.0),
                DockEdge::Top => (0.0, -drift), _ => (0.0, drift),
            };
            if let Some(panel) = panel {
                let panel = panel.offset(tx, ty);
                c.set_alpha(reveal);
                let bridge = if vertical {
                    Rect::new(panel.x.min(card.right()), panel.y, panel.w + 6.0, panel.h)
                } else {
                    Rect::new(panel.x, panel.y.min(card.bottom()), panel.w, panel.h + 6.0)
                };
                c.fill_rect(bridge, Color::white(0.01));
                c.fill_rrect(panel, 14.0, self.surface.tint(base, self.options.opacity, true, false));
                c.stroke_rrect(panel, 14.0, self.accent.with_alpha(0.26), 1.0);
                c.set_alpha(1.0);
            }
            if let Some((_, dest, _)) = drag {
                c.fill_rrect(dest, 8.0, self.accent.with_alpha(0.24));
                c.stroke_rrect(dest, 8.0, self.accent, 1.5);
            }
            for (i, item) in self.items.iter().take(tile_count).enumerate().skip(first) {
                if drag.is_some_and(|(from,_,_)| i == from) { continue; }
                let t = if i >= bar_count { tiles[i].offset(tx, ty) } else { tiles[i] };
                if let Some((a,b)) = span {
                    let center = if vertical { t.center().y } else { t.center().x };
                    let radius = if self.hover == Some(i) && !vertical { TIP_WIDTH * 0.5 + 2.0 } else { t.w * 0.5 + 17.0 };
                    if center + radius < a || center - radius > b { continue; }
                }
                if i > 0 && i < bar_count && item.divider_before(&self.items[i - 1]) {
                    let last = tiles[i - 1];
                    let line = if vertical {
                        Rect::new(t.center().x - 10.0, (last.bottom() + t.y) * 0.5, 20.0, 1.0)
                    } else {
                        Rect::new((last.right() + t.x) * 0.5, t.center().y - 10.0, 1.0, 20.0)
                    };
                    c.fill_rect(line, Color::white(0.26));
                }
                if item.button == Button::Tray && item.tray.is_none() { continue; }
                let hovered = Some(i) == self.hover && self.drag_target.is_none();
                let motion = &item.motion;
                let presence = (motion.presence.value * 0.01).clamp(0.0, 1.0) * if i >= bar_count { reveal } else { 1.0 };
                if presence < 0.01 { continue; }
                let active = (motion.active.value * 0.01).clamp(0.0, 1.0);
                let hot = if self.drag_target.is_none() { (motion.hot.value * 0.01).clamp(0.0, 1.0) } else { 0.0 };
                let z = if i < bar_count && self.drag_target.is_none() {
                    motion.zoom.value - trim
                } else { 0.0 };
                let mini = (motion.minimized.value * 0.01).clamp(0.0, 1.0);
                let grouped = item.button == Button::App && item.windows.len() > 1;

                let base = Self::icon_base(self.options.icon_scale as f32, t.w);
                let depth = motion.press.depth();
                let press = 1.0 - 0.11 * depth;
                let icon_size = base * (1.0 + z - 0.04 * mini) * press * (0.40 + 0.60 * presence);
                let icon_size = match item.button {
                    Button::Tray | Button::Volume | Button::TrayOverflow | Button::Desktop => icon_size.min(18.0),
                    _ => icon_size,
                };
                let inset = (t.w - icon_size) / 2.0;
                let mut r = Rect::new(t.x + inset, t.y + inset, t.w - 2.0 * inset, t.h - 2.0 * inset);
                let (hop, squash) = dock_motion::bounce(motion.hop);
                if squash > 0.0 {
                    let (x,y) = if vertical { (0.035,-0.03) } else { (-0.03,0.035) };
                    r = r.inset(x*r.w*squash, y*r.h*squash);
                }
                let lift = 4.0 * z.max(0.0) / 0.34 + hop + motion.lift.value - 7.0*(1.0-presence);
                match self.edge {
                    DockEdge::Top => r.y += lift,
                    DockEdge::Left => r.x += lift,
                    DockEdge::Right => r.x -= lift,
                    _ => r.y -= lift,
                }
                // Apply the same lift and scale to fixed-size glyphs, text and the cat.
                let control_transform = if item.button != Button::App && (z != 0.0 || depth != 0.0) {
                    let saved = c.save_transform();
                    let rise = 4.0 * z.max(0.0) / 0.34;
                    let (dx,dy) = match self.edge {
                        DockEdge::Left => (rise,0.0), DockEdge::Right => (-rise,0.0),
                        DockEdge::Top => (0.0,rise), _ => (0.0,-rise),
                    };
                    c.translate(dx,dy);
                    c.scale_about(t.center(), (1.0 + z) * press);
                    let size = match item.button {
                        Button::Tray | Button::Volume | Button::TrayOverflow | Button::Desktop => base.min(18.0),
                        _ => base,
                    };
                    r = t.inset((t.w-size)*0.5,(t.h-size)*0.5);
                    Some(saved)
                } else { None };
                let glyph = match item.button {
                    Button::Start => Some(Icon::Windows),
                    Button::Search => Some(Icon::Search),
                    Button::Volume => Some(volume_icon(self.volume)),
                    Button::TrayOverflow => Some(Icon::Tray),
                    Button::Trash => item.icon.is_none().then_some(Icon::Trash),
                    Button::Mic => Some(Icon::Mic),
                    Button::Network => Some(Icon::Gauge),
                    Button::Battery => Some(if self.power.charging { Icon::Bolt } else { Icon::Battery }),
                    Button::Quick => Some(Icon::Sliders),
                    Button::Desktop => Some(Icon::Screen),
                    Button::Clock | Button::App | Button::Tray | Button::Language => None,
                };
                if item.button == Button::TrayOverflow {
                    use poni_core::geom::Point;
                    let p = r.center();
                    for side in [-5.0, 5.0] {
                        let (x, y) = if vertical { (-tip_x, side) } else { (side, -tip_y) };
                        c.line(Point::new(p.x + x, p.y + y), Point::new(p.x + tip_x, p.y + tip_y), Color::white(0.9), 1.8);
                    }
                } else if item.button == Button::Start && self.options.start_cat {
                    self.cat.draw(&mut c, t, self.accent, self.season);
                } else if item.button == Button::Start && self.options.start_logo == DockStartLogo::Windows {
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
                    if glyph == Icon::Screen && depth > 0.0 {
                        c.icon(Icon::ScreenLight, r, color.mul_alpha(depth));
                    }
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
                } else if let Some(image) = &item.icon {
                    c.with_alpha(presence * (1.0 - 0.12 * mini), |c| c.image(image, r, 0.0));
                } else {
                    c.icon(Icon::App, r, Color::white(0.7 * presence));
                }
                if let Some(saved) = control_transform { c.restore_transform(saved); }
                if item.button == Button::App && self.options.badges && !self.badges.is_empty() {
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
                let run = (motion.running.value * 0.01).clamp(0.0, 1.0);
                if run > 0.01 {
                    let ink = Color::lerp(Color::white(1.0), self.accent, active)
                        .with_alpha((0.70 + 0.30 * active - 0.30 * mini) * run);
                    let length = (4.0 + active * 10.0) * run;
                    let mark = if vertical {
                        let x = if self.edge == DockEdge::Left { t.x } else { t.right() - 3.0 };
                        Rect::new(x, t.center().y - length / 2.0, 3.0, length)
                    } else {
                        let y = if self.edge == DockEdge::Top { t.y } else { t.bottom() - 3.0 };
                        Rect::new(t.center().x - length / 2.0, y, length, 3.0)
                    };
                    if grouped {
                        let (dx,dy) = if vertical { (0.0,3.5) } else { (3.5,0.0) };
                        c.fill_rrect(mark.offset(-dx,-dy), 1.5, ink);
                        let dot = mark.offset(dx,dy);
                        c.fill_rrect(Rect::new(dot.right()-3.0, dot.bottom()-3.0,3.0,3.0),1.5,ink);
                    } else {
                        c.fill_rrect(mark, 1.5, ink);
                    }
                }
                if !cat_only && hovered && motion.hop == 0.0 && self.slide.value < 1.0 && self.preview.is_none() && (panel.is_none() || i >= bar_count) {
                    let raw = item.name.lines().map(str::trim).filter(|s| !s.is_empty()).take(2).collect::<Vec<_>>().join(" · ");
                    let name = clean_label(&raw);
                    let pending;
                    let name = if item.tray.as_ref().is_some_and(|icon| icon.callback == 0 && crate::dock_tray::sign_page(icon.id).is_none()) {
                        pending = format!("{name} · Waiting for app");
                        pending.as_str()
                    } else { name };
                    let group;
                    let name = if grouped {
                        group = format!("{}  ·  {} windows", name, item.windows.len());
                        group.as_str()
                    } else { name };
                    let style = TextStyle::new(13.0).weight(Weight::Semibold).center();
                    let width = (c.measure(name, &style, TIP_WIDTH).0 + 24.0).clamp(54.0, TIP_WIDTH);
                    let anchor = panel.unwrap_or(card);
                    let label = if vertical {
                        let x = if self.edge == DockEdge::Left { anchor.right() + 6.0 } else { anchor.x - width - 6.0 };
                        Rect::new(x, centered(t.center().y, 30.0, self.size.1), width, 30.0)
                    } else {
                        let y = if self.edge == DockEdge::Top { anchor.bottom() + 6.0 } else { anchor.y - 36.0 };
                        Rect::new(centered(t.center().x, width, self.size.0), y, width, 30.0)
                    };
                    c.with_alpha(hot, |c| {
                        c.fill_rrect(label, 10.0, background.with_alpha(0.99));
                        c.stroke_rrect(label, 10.0, Color::white(0.15), 1.0);
                        c.text(name, label.inset(7.0,0.0), &style);
                    });
                }
            }
            if let Some((from, _, r)) = drag {
                if let Some(icon) = &self.items[from].icon { c.image(icon, r, 0.0); }
                else { c.icon(Icon::App, r, self.accent); }
            }
            if dirty != full { c.unclip(); }
        }
        self.tile_cache = tiles;
        let _ = self.gfx.end();
        let _ = self.gfx.present(self.at.0, self.at.1);
        unsafe {
            if !cfg!(test) && !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}
