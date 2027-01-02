//! The app: owns the island window, state, renderer and services; routes
//! window messages, service events and page commands.

use crate::activities::{self, Mode};
use crate::clock;
use crate::commands::{Command, MediaCmd, NotifyCmd, OyenzaCmd, PairCmd, PhoneCmd};
use crate::events::{AppEvent, AppleMusicStatus, EventSink, OyenzaEvent, SendHwnd, WM_APP_APPBAR, WM_APP_EVENT, WM_APP_FRAME, WM_APP_TRAY};
use crate::gfx::{px_rect, px_union, scale_about, union_rect, Canvas, Gfx, HitMask};
use crate::icons::Icon;
use crate::island::{Geom, Island, SHOULDER};
use crate::pages::{self, PageKind};
use crate::paths;
use crate::pill;
use crate::services::notifications::NotifyEvent;
use crate::services::{self, Services};
use crate::dock_host;
use crate::settings_host::{self, SettingsWindow};
use crate::settings_window::Section;
use crate::state::{
    AppState, FpsAccess, HudKind, InlineAction, LyricsState, LyricsStatus, Notice, NoticeAction, NotifyAccess, OyenzaLink, PairedPhone, PhoneAsk,
    PhoneDrop, PhoneTransfer, PhoneView,
};
use crate::tray::{self, Tray};
use crate::ui::{wid, CursorKind, Hit, Input, KeyInput, MouseButton, Ui};
use crate::window::{self, FrameClock, FrameTick, MonitorInfo};
use crate::{dragdrop, selftest, shell};
use poni_core::spot;
use poni_core::frametime::{ambient_divisor, MotionStats};
use poni_core::geom::{palette, Color, Point, Rect};
use poni_core::oyenza;
use poni_core::pairdrop::{MeetEvent, PeerEvent};
use poni_core::phonedrop::{Event as PhoneEvent, QrMatrix};
use poni_core::settings::{GlowStyle, IdleStyle, Settings, Theme};
use poni_core::settings::MonitorChoice;
use poni_core::store::{load_json, parse_json, save_json_atomic, LoadOutcome, Store};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use windows::core::{w, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Not exported by windows-rs 0.58's WindowsAndMessaging module.
const WM_MOUSELEAVE: u32 = 0x02A3;

const TIMER_HOVER: usize = 1;
const TIMER_COLLAPSE: usize = 2;
const TIMER_WAKE: usize = 3;
const TIMER_SAVE: usize = 4;
const TIMER_STATS: usize = 5;
const TIMER_MINUTE: usize = 6;
pub const TIMER_SELFTEST: usize = 7;
const TIMER_TRAY: usize = 8;
const TIMER_RAISE: usize = 9;
const TIMER_DOCK_NET: usize = 12;
const TIMER_APPS: usize = 13;
const TIMER_FILES: usize = 14;
const TIMER_CLIPS: usize = 15;
use crate::services::search::watch::{Watch as SearchWatch, APPS_CHANGED, FILES_CHANGED};
/// Alt+Space: Search (fork).
const HOTKEY_SEARCH: i32 = 3;
/// Raises that follow a new foreground window, and their spacing.
const RAISE_REPEATS: u8 = 4;
const RAISE_INTERVAL_MS: u32 = 500;

const WM_CAPTURECHANGED_: u32 = 0x0215;
const WM_WTSSESSION_CHANGE_: u32 = 0x02B1;
const WTS_SESSION_LOCK_: usize = 7;
const WTS_SESSION_UNLOCK_: usize = 8;

/// Steps for copying the Apple Music token (README).
const APPLE_MUSIC_HELP_URL: &str = "https://github.com/lucacadalora/oyenza-studio#apple-music-lyrics";
/// Phone drop closes itself after this long without a request from a phone.
const PHONE_IDLE_S: f64 = 600.0;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Posted messages that arrived while the app was borrowed (a nested
    /// message loop ran inside a handler). Replayed when the borrow ends.
    static MISSED: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
    // Creating a thumbnail can pump messages. Every Tab and Alt release
    // must be handled in order, including those received during that call.
    static MISSED_SWITCH: RefCell<std::collections::VecDeque<usize>> = const { RefCell::new(std::collections::VecDeque::new()) };
    /// A WM_APP_FRAME was swallowed: re-arm the frame clock.
    static FRAME_MISSED: Cell<bool> = const { Cell::new(false) };
}

/// Modal work that must run without the App borrowed (it pumps messages).
pub enum Deferred {
    SettingsFile(HWND, bool),
    DragOut(Vec<String>),
    Menu(POINT),
    DockContext(dock_host::dock_context::Request),
    DockCommand(Box<dock_host::dock_context::Commands>, dock_host::dock_context::Command),
}

pub fn main_entry() -> i32 {
    clock::mono(); // Start the clock before Windows initialization.
    let args: Vec<String> = std::env::args().collect();
    if let Some(pid) = args.iter().position(|a| a == crate::dock_taskbar::GUARD_ARG).and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()) {
        crate::dock_taskbar::watchdog(pid);
        return 0;
    }
    // Show over games' one-time OK runs this exe elevated, just for this.
    if let Some(i) = args.iter().position(|a| a == services::frames::ALLOW_ARG) {
        return services::frames::allow_main(args.get(i + 1).map_or("", String::as_str));
    }
    let selftest_dir = args.iter().position(|a| a == "--selftest").map(|i| args.get(i + 1).cloned().unwrap_or_else(|| "selftest-out".into()));
    if let Some(dir) = &selftest_dir {
        let home = std::path::Path::new(dir).join("home");
        let _ = std::fs::remove_dir_all(&home);
        std::env::set_var("PONI_HOME", &home);
    }
    crate::plog::init(paths::log_path());
    pinfo!("Poni {} starting (args: {:?})", env!("CARGO_PKG_VERSION"), &args[1..]);
    std::panic::set_hook(Box::new(|info| {
        perror!("panic: {info}");
    }));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // Single instance (the self-test may run next to a normal instance).
    let mutex_name = if selftest_dir.is_some() { w!("Local\\Poni.Island.SelfTest") } else { w!("Local\\Poni.Island") };
    let _mutex = unsafe { CreateMutexW(None, true, mutex_name) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        pinfo!("another instance is running; exiting");
        return 0;
    }
    if selftest_dir.is_none() { crate::dock_taskbar::recover(); }
    if selftest_dir.is_none() && crate::autostart::packaged() {
        services::notifications::policy::recover();
    }
    if let Err(e) = unsafe { OleInitialize(None) } {
        perror!("OleInitialize failed: {e}");
        return 2;
    }
    if crate::autostart::packaged() {
        pinfo!("running as an MSIX package");
    }
    let code = match run(selftest_dir) {
        Ok(code) => code,
        Err(e) => {
            perror!("fatal: {e}");
            3
        }
    };
    unsafe { OleUninitialize() };
    pinfo!("Poni exiting with code {code}");
    code
}

fn run(selftest_dir: Option<String>) -> Result<i32> {
    window::register_classes(island_wndproc, helper_wndproc)?;
    if let Err(e) = crate::dock_preview::register(dock_wndproc) { pwarn!("dock preview: class not registered ({e})"); }
    if let Err(e) = dock_host::register(dock_wndproc) {
        pwarn!("dock: class not registered ({e})");
    }
    if let Err(e) = settings_host::register(settings_wndproc) {
        pwarn!("settings window: class not registered ({e})");
    }
    let hwnd = window::create_island_window()?;
    let helper = window::create_helper_window()?;
    pinfo!("windows created");

    let (raw_settings, s_out): (Settings, _) = load_json(&paths::settings_path());
    if let Some(m) = s_out.message() {
        pwarn!("settings: {m}");
    }
    let settings = raw_settings.clone().sanitized();
    // Write new files, and write migrated / clamped values back so a
    // migration (e.g. the v2 hover delay) happens once and sticks.
    if s_out == LoadOutcome::Missing || (settings != raw_settings && s_out.writable()) {
        if let Err(e) = save_json_atomic(&paths::settings_path(), &settings) {
            pwarn!("saving settings failed: {e}");
        } else if s_out != LoadOutcome::Missing {
            pinfo!("settings: wrote back migrated / out-of-range values (v{})", settings.settings_version);
        }
    }
    let (store, d_out): (Store, _) = load_json(&paths::store_path());
    if let Some(m) = d_out.message() {
        pwarn!("data: {m}");
    }

    let (tx, rx) = mpsc::channel();
    let sink = EventSink::new(tx, SendHwnd::new(hwnd));
    let app = App::new(hwnd, helper, sink, rx, settings, store, selftest_dir, s_out.writable(), d_out.writable())?;
    APP.with(|c| *c.borrow_mut() = Some(app));
    with_app(|app| app.start());
    pinfo!("started; entering message loop");

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let code = APP.with(|c| c.borrow_mut().take().map(|mut a| a.shutdown()).unwrap_or(0));
    Ok(code)
}

/// Run `f` with the app if it isn't already borrowed (re-entrancy safe).
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    let (r, hwnd) = APP.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(app) => {
                let r = f(app);
                while let Some(key) = MISSED_SWITCH.with(|q| q.borrow_mut().pop_front()) {
                    app.switch_key(key);
                }
                if FRAME_MISSED.with(|m| m.replace(false)) {
                    app.clock.frame_handled();
                    app.request_frame();
                }
                (Some(r), Some(app.hwnd))
            }
            None => (None, None),
        },
        Err(_) => (None, None),
    });
    // Re-post messages a nested loop swallowed while we were borrowed.
    if let Some(hwnd) = hwnd {
        let missed = MISSED.with(|m| std::mem::take(&mut *m.borrow_mut()));
        for (msg, wp, lp) in missed {
            unsafe {
                let _ = PostMessageW(hwnd, msg, wp, lp);
            }
        }
    }
    r
}

/// Remember a message that couldn't be handled because the app was borrowed.
fn note_missed(msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match msg {
        WM_APP_FRAME => {
            FRAME_MISSED.with(|f| f.set(true));
            true
        }
        WM_APP_EVENT | WM_CLIPBOARDUPDATE | APPS_CHANGED | FILES_CHANGED | WM_MOUSELEAVE | WM_TIMER | WM_LBUTTONUP | WM_APP_TRAY | WM_APP_APPBAR => {
            MISSED.with(|m| {
                let mut v = m.borrow_mut();
                if v.len() < 64 && !(msg != WM_TIMER && v.iter().any(|x| x.0 == msg && x.1 == wp)) {
                    v.push((msg, wp, lp));
                }
            });
            true
        }
        _ => false,
    }
}

const GAME_READOUT: Mode = Mode::Activity(activities::Activity::Game);

// The GPU visual already passes clicks through. Its layered input window
// doubles as the software renderer, so this covers both rendering paths.
fn set_game_click_through(hwnd: HWND, on: bool) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_TRANSPARENT.0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if on { style | flag } else { style & !flag });
        if on && GetCapture() == hwnd {
            let _ = ReleaseCapture();
        }
    }
}

// Discard button messages already queued before Windows changed the hit test.
fn game_mouse_reply(mode: Mode, msg: u32) -> Option<LRESULT> {
    if mode != GAME_READOUT {
        return None;
    }
    match msg {
        WM_NCHITTEST => Some(LRESULT(HTTRANSPARENT as isize)),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_RBUTTONUP | WM_CONTEXTMENU => Some(LRESULT(0)),
        _ => None,
    }
}

unsafe extern "system" fn island_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA {
        return LRESULT(0);
    }
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_island(msg, wp, lp, &mut deferred));
    for d in deferred {
        run_deferred(d);
    }
    match res {
        Some(Some(r)) => r,
        Some(None) => DefWindowProcW(hwnd, msg, wp, lp),
        None if note_missed(msg, wp, lp) => LRESULT(0),
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn helper_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_helper(msg, wp, lp, &mut deferred));
    for d in deferred {
        run_deferred(d);
    }
    match res {
        Some(Some(r)) => r,
        Some(None) => DefWindowProcW(hwnd, msg, wp, lp),
        None if msg == crate::events::WM_APP_SWITCH => {
            MISSED_SWITCH.with(|q| q.borrow_mut().push_back(wp.0));
            LRESULT(0)
        }
        // Helper messages are re-posted to the island window, which forwards
        // tray/appbar ids back to the helper handler.
        None if matches!(msg, WM_APP_TRAY | WM_APP_APPBAR) => {
            let _ = note_missed(msg, wp, lp);
            LRESULT(0)
        }
        None => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// The dock's messages (`dock_host`).
unsafe extern "system" fn dock_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_dock_window(hwnd, msg, wp, lp, &mut deferred));
    for d in deferred { run_deferred(d); }
    match res {
        Some(Some(r)) => r,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn typed_char(wp: WPARAM, high: &mut Option<u16>) -> Option<char> {
    let u = wp.0 as u32;
    if (0xD800..0xDC00).contains(&u) {
        *high = Some(u as u16);
        None
    } else if (0xDC00..0xE000).contains(&u) {
        high.take().and_then(|h| char::decode_utf16([h, u as u16]).next().and_then(|r| r.ok()))
    } else {
        *high = None;
        char::from_u32(u)
    }
}

fn edit_key(hwnd: HWND, wp: WPARAM, keys: &mut Vec<KeyInput>) {
    let k = match VIRTUAL_KEY(wp.0 as u16) {
        VK_BACK => Some(KeyInput::Backspace),
        VK_DELETE => Some(KeyInput::Delete),
        VK_RETURN => Some(KeyInput::Enter),
        VK_ESCAPE => Some(KeyInput::Escape),
        VK_LEFT => Some(KeyInput::Left),
        VK_RIGHT => Some(KeyInput::Right),
        VK_UP => Some(KeyInput::Up),
        VK_DOWN => Some(KeyInput::Down),
        VK_HOME => Some(KeyInput::Home),
        VK_END => Some(KeyInput::End),
        VK_V if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 => {
            if let Some(text) = services::clipboard::read_text(hwnd) {
                for c in text.chars().filter(|c| !c.is_control()) {
                    keys.push(KeyInput::Char(c));
                }
            }
            None
        }
        _ => None,
    };
    if let Some(k) = k {
        keys.push(k);
    }
}

/// The Settings window's messages (`settings_window`).
unsafe extern "system" fn settings_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut deferred = Vec::new();
    let res = with_app(|app| app.handle_settings_window(hwnd, msg, wp, lp, &mut deferred));
    for d in deferred {
        run_deferred(d);
    }
    match res {
        Some(Some(r)) => r,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn show_dock_commands(commands: Box<dock_host::dock_context::Commands>) {
    with_app(|app| {
        if let Some(d) = app.dock_windows.iter_mut().find(|d| d.hwnd == commands.request.dock) {
            if let Err(e) = d.show_context(commands) { pwarn!("Windows app menu: {e}"); }
        }
    });
}

fn run_deferred(d: Deferred) {
    match d {
        Deferred::SettingsFile(owner, restore) => {
            let title = w!("Backup & Restore");
            let file = match settings_host::choose_backup(owner, restore) {
                Ok(Some(file)) => file,
                Ok(None) => return,
                Err(e) => {
                    pwarn!("opening backup picker: {e}");
                    unsafe { MessageBoxW(owner, w!("Could not open the file picker."), title, MB_ICONERROR); }
                    return;
                }
            };
            let (message, icon) = match with_app(|app| app.settings_file(file, restore)) {
                Some(Ok(path)) => {
                    let status = if restore { "Settings restored. Previous settings saved to" } else { "Settings exported to" };
                    (format!("{status}\n\n{}", settings_host::backup_location(&path).display()), MB_ICONINFORMATION)
                }
                Some(Err(e)) => {
                    pwarn!("settings backup: {e}");
                    let status = if restore { "Nothing was restored." } else { "Could not export settings." };
                    (format!("{status}\n\n{e}"), MB_ICONERROR)
                }
                None => return,
            };
            unsafe { MessageBoxW(owner, &windows::core::HSTRING::from(message), title, icon); }
        }
        Deferred::DockContext(request) => {
            match request.commands() {
                Ok(commands) => show_dock_commands(commands),
                Err(e) => pwarn!("Windows app menu: {e}"),
            }
        }
        Deferred::DockCommand(mut commands, command) => {
            use dock_host::dock_context::{Command, Selection};
            // Shell extensions can pump messages. Recheck the owner after returning.
            let Command::Run(id) = command else {
                commands.navigate(command);
                show_dock_commands(commands);
                return;
            };
            let request = &commands.request;
            let result = match commands.invoke(id) {
                Ok(Selection::Cancel)=>return,
                Ok(value)=>value,
                Err(e)=>{pwarn!("Windows app menu: {e}");return;}
            };
            with_app(|app| {
                let Some(d)=app.dock_windows.iter_mut().find(|d|d.hwnd==request.dock) else {return};
                if let Selection::Start(pin) = result {
                    app.update_start_pins(Some(pin));
                    return;
                }
                if d.menu.as_ref().is_some_and(|m| m.hwnd==request.owner) {d.menu=None;}
                match result {
                    Selection::Pin{path,unpin}=>{
                        app.st.settings.dock_options.pins=Some(d.apply_pin(path,unpin));
                        app.save_settings();
                    }
                    Selection::Remove(path)=>{
                        let removed=&mut app.st.settings.dock_options.removed_recommendations;
                        if !removed.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
                            removed.push(path);
                            app.save_settings();
                        }
                    }
                    _=>{}
                }
                dock_host::dock_start::invalidate();
                app.dock_policy_dirty=true;
                app.request_frame();
            });
        }
        Deferred::DragOut(paths) => {
            with_app(|app| app.release_mouse());
            if let Err(e) = dragdrop::drag_out(&paths) {
                pwarn!("drag out failed: {e}");
            }
            with_app(|app| app.request_frame());
        }
        Deferred::Menu(pt) => {
            let Some((helper, items, theme, accent)) = with_app(|app| {
                // Right-clicked on the open island (the tray's menu leaves it as it is).
                app.menu_open = app.expanded && app.hovering;
                let items = tray::menu_items(&app.st.settings, app.st.pinned, &app.st.oyenza.link, false, crate::updates::menu_line(&app.st));
                (app.helper, items, app.st.settings.theme, app.st.accent)
            }) else {
                return;
            };
            let cmd = tray::show_menu(helper, pt, &items, theme, accent);
            with_app(|app| {
                app.menu_closed();
                if let Some(cmd) = cmd {
                    app.on_menu(cmd);
                }
            });
        }
    }
}

pub struct App {
    hwnd: HWND,
    helper: HWND,
    gfx: Gfx,
    pub st: AppState,
    island: Island,
    mode: Mode,
    input: Input,
    hits: Vec<Hit>,
    hovering: bool,
    expanded: bool,
    /// Temporary user choice, cleared on the next opening.
    quick_hidden: bool,
    drag_hover: bool,
    text_focus: bool,
    search_open: bool,
    app_watch: Option<SearchWatch>,
    file_watch: Option<SearchWatch>,
    clip_watch: Option<pages::clips::Watch>,
    control_open: bool,
    radio_watch: Option<services::control::RadioWatch>,
    font_due: Option<f64>,
    font_busy: bool,
    prev_foreground: HWND,
    monitor: MonitorInfo,
    /// The Settings window, while it is open.
    settings_win: Option<SettingsWindow>,
    /// The dock of pinned apps (fork), while it is switched on.
    dock_windows: Vec<dock_host::DockWindow>,
    dock_bin: Option<dock_host::dock_bin::Bin>,
    dock_policy_dirty: bool,
    dock_environment: (bool, bool, bool, bool),
    dock_guard: Option<crate::dock_taskbar::Guard>,
    dock_tray: Option<crate::dock_tray::host::TrayHost>,
    dock_tray_dirty: bool,
    dock_pins: Option<crate::dock_pins::Watcher>,
    dock_pins_dirty: bool,
    dock_keys: Option<crate::dock_keys::NumberKeys>,
    dock_keys_failed: bool,
    switcher: Option<crate::dock_preview::Preview>,
    switch_origin: HWND,
    switch_history: crate::dock_preview::SwitchHistory,
    dock_net: bool,
    dock_net_last: Option<(f64, u64, u64)>,
    dock_badges: std::collections::HashMap<u32, (String, String)>,
    dock_badge_counts: std::collections::HashMap<String, u32>,
    dock_badges_waiting: bool,
    dock_badges_touched: HashSet<u32>,
    dock_tried: bool,
    clock: FrameClock,
    dock_only: bool,
    sink: EventSink,
    rx: Receiver<AppEvent>,
    services: Option<Services>,
    /// The Glass theme's screen copy, light/dark choice and glass.
    glass: crate::glass::Glass,
    in_selftest: bool,
    /// The glass was still changing on the last frame (turning light or dark).
    glass_moving: bool,
    /// Animation time of the last frame (the vblank it was shown on).
    last_frame_t: f64,
    /// The window: a fixed-size surface the island is drawn in, centred on
    /// the monitor unless the island was dragged along the top edge.
    surface: Surface,
    /// The island's centre in the window, DIPs (where it hangs from): where
    /// it rests (`home_cx`), unless its outline needs more room there.
    cx: f32,
    /// Where the island's centre rests in the window, DIPs: the window's
    /// middle, or off it once dragged towards an edge (`place_surface`).
    home_cx: f32,
    /// Canvas pixels drawn last frame (the next frame clears them).
    prev_canvas_px: Option<RECT>,
    /// GPU renderer: the hit mask last pushed to the window, and when.
    mask: Option<(HitMask, f64)>,
    /// Smoothness of the morph in progress (logged when it settles).
    motion: Option<MotionStats>,
    motion_name: &'static str,
    /// Motions logged so far, and when a hitchy one was last logged.
    motions_logged: u32,
    hitch_logged_at: f64,
    /// Per-frame timing of the first few morphs (for the log): vblanks since
    /// the last frame, then ms from vblank to drawing, to draw, to present
    /// and to update the hit mask.
    trace: Vec<(u32, [f32; 4])>,
    /// DWM's counters when the morph began (refreshes, frames composed,
    /// frames missed), to tell our dropped frames from the compositor's.
    dwm_at_start: Option<(u64, u64, u64)>,
    /// Log lines written off the frame path (file writes can take tens of ms).
    log_queue: Vec<String>,
    /// Self-test: read the next frame back, and where it was.
    capture_next: bool,
    capture_rect: RECT,
    fullscreen_hidden: bool,
    /// The last full-screen state reported, hidden or not.
    fullscreen_on: bool,
    volume_keys: bool,
    fork_started: bool,
    /// When the front full-screen window first looked like a game.
    /// Step aside: the app windows at the top edge of the island's monitor
    /// (screen pixels, cut to the band along it), as last reported.
    top_windows: Vec<[i32; 4]>,
    /// Follow-up raises still due (TIMER_RAISE).
    raises_left: u8,
    wake_at: Option<f64>,
    /// Window classes already logged for covering the island (once each).
    covered_by: HashSet<String>,
    shown: bool,
    stats_on: bool,
    /// The System page's sampler thread: from the start while its history is
    /// kept (`Settings::system_history_on`: System on, its history kept),
    /// else from the first time the page opens or a game's readout needs it.
    sysmon: Option<services::sysmon::SysMon>,
    /// The System page is open (its readings come each second).
    sysmon_on: bool,
    /// What the System reader was last told about nobody being there and battery saver.
    sysmon_rest: poni_core::sysmon::Rest,
    /// The Oyenza page is on screen: its day list stays live (`services::oyenza`).
    oyenza_watch: bool,
    /// The Today page is on screen: the worker asks for the day (`services::oyenza`).
    today_watch: bool,
    /// Show over games: the game's frames, counted while the readout shows.
    frames: Option<services::frames::Frames>,
    /// The foreground game whose frames count.
    game_pid: Option<u32>,
    /// App icons the System page asked for and hasn't got yet (the Shelf's
    /// thumbnail worker answers both pages with the same event).
    icon_wait: HashSet<String>,
    tray: Option<Tray>,
    taskbar_created_msg: u32,
    selftest: Option<selftest::SelfTest>,
    exit_code: i32,
    /// Settings as last written to disk (to diff page-made changes).
    saved_settings: Settings,
    /// False when the file existed but couldn't be read: never overwrite it.
    settings_writable: bool,
    store_writable: bool,
    /// The current press started as a double-click (its click is ignored).
    dbl_press: bool,
    /// Pending high surrogate from WM_CHAR.
    high_surrogate: Option<u16>,
    /// Unconsumed wheel notches accumulated for page switching.
    wheel_acc: f32,
    wheel_t: f64,
    page_switch_t: f64,
    reduce_motion: bool,
    /// Session locked / display off: pause ambient animation.
    locked: bool,
    display_off: bool,
    tray_retries: u32,
    /// Content of the previous mode, fading out while the outline morphs:
    /// (mode, start time, its geometry, the opacity it fades from).
    outgoing: Option<(Mode, f64, Geom, f32)>,
    /// A page switch in progress: (from page, start time, slide direction).
    page_anim: Option<(PageKind, f64, f32)>,
    /// Where the hover (dwell) timer was last armed; None when it isn't.
    hover_arm: Option<Point>,
    /// The pointer left the open island: close it on the next frame.
    collapse_due: bool,
    /// When the pointer last closed the island by leaving it.
    left_at: f64,
    /// The right-click menu is open over the open island. The pointer on
    /// the menu has left the island as far as Windows is concerned, so the
    /// menu holds the island open until it closes.
    menu_open: bool,
    /// Phone drop's web server while the Shelf's phone panel is open.
    phone: Option<services::phonedrop::PhoneDrop>,
    /// The Shelf paths last handed to it (to notice changes).
    phone_offer: Vec<String>,
    /// The Shelf paths last handed to the paired-phones service.
    pair_offer: Option<Vec<String>>,
    /// Whether the island floated when the window was last laid out (its
    /// room differs: see `sync_room`).
    laid_floating: bool,
    /// The spot along the top edge (`Settings::island_x`) the window was
    /// last laid out for (see `sync_spot`).
    laid_spot: Option<f32>,
    /// A press on the closed island, which a sideways move turns into a drag.
    grab: Option<Grab>,
    /// Notifications' listener while it is on; None while it's
    /// off, in the download (no package identity) and in the self-test.
    notify: Option<services::notifications::Listener>,
    /// One fresh banner, eligible only after the notice is actually drawn.
    pending_banner: Option<(u32, i64)>,
    banner_policy: services::notifications::policy::Policy,
}

/// The island window: position and size in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Surface {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// A press on the closed island: let go where it was, it opens the
/// island; moved sideways first, it drags the island along the top edge.
#[derive(Clone, Copy, Debug)]
struct Grab {
    /// Where the pointer was pressed, screen pixels across.
    from_px: i32,
    /// The island's centre then, DIPs from the monitor's left edge.
    centre: f32,
    /// The pointer went past `spot::DRAG_SLOP`: a drag, not a click.
    moved: bool,
}

/// The grow springs overshoot by about 3 %; the surface leaves 5 %.
const OVERSHOOT: f32 = 1.05;
/// Hit-mask updates while the island moves (the mask is invisible, so it
/// may trail the outline by a frame or two).
const MASK_INTERVAL: f64 = 1.0 / 30.0;

/// How long outgoing content takes to fade (seconds).
const OUTGOING_FADE: f64 = 0.14;
/// Page switch cross-fade duration (seconds).
const PAGE_SWITCH: f64 = 0.26;
/// Pointer travel (DIPs) that restarts the hover dwell: the island opens
/// only once the pointer rests on it, not when it brushes past.
const DWELL_SLOP: f32 = 4.0;
/// The pointer coming back onto the island this soon after leaving it
/// (while it is still shrinking) opens it again at once, from where the
/// outline is: overshooting an edge costs no close-and-reopen.
const REOPEN_S: f64 = 0.3;
/// A hold that kept the island open (typing, a file drag, Phone drop, the
/// pin) ended while the pointer is elsewhere: close after this grace, so
/// the change can be seen.
const HOLD_GRACE_MS: u32 = 380;
/// Collapsed pill growth (w, h, radius) while the pointer is on it.
const HOVER_LIFT: (f32, f32, f32) = (12.0, 4.0, 2.0);
/// Step aside: an app window is at the top when its top edge is within this
/// many DIPs of the edge the island hangs from (a maximized window overhangs
/// it, a snapped one starts on it). One placed lower keeps its title and
/// tabs below the island, which covers a sliver of its frame at most.
const TOP_BAND: f32 = 8.0;
/// How long the inline notice pill shows its check mark (seconds).
const INLINE_DONE_S: f64 = 0.6;
/// Incoming content starts at this scale and this many DIPs up, and
/// settles down from the bezel as it fades in.
const CONTENT_SCALE_FROM: f32 = 0.94;
const CONTENT_DROP: f32 = 6.0;
/// Smallest scale the outgoing content shrinks to as the outline narrows.
const GHOST_MIN_SCALE: f32 = 0.6;

/// How much of the outgoing content still shows `age` seconds into its fade
/// (a smoothstep: it holds, then leaves).
fn outgoing_left(age: f64) -> f32 {
    let t = ((age / OUTGOING_FADE) as f32).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

impl App {
    #[allow(clippy::too_many_arguments)]
    fn new(
        hwnd: HWND,
        helper: HWND,
        sink: EventSink,
        rx: Receiver<AppEvent>,
        settings: Settings,
        store: Store,
        selftest_dir: Option<String>,
        settings_writable: bool,
        store_writable: bool,
    ) -> Result<Self> {
        let monitor = window::pick_monitor(settings.monitor);
        let gfx = Gfx::new(monitor.dpi as f32, hwnd)?;

        let mut st = AppState::new(settings, store);
        st.now = clock::mono();
        st.local = clock::local_now();
        st.unix = clock::unix_now();
        st.accent = theme_accent(st.settings.theme);
        // Notifications only where Windows lets this copy read them (the Store copy).
        st.notify_can = crate::autostart::packaged();
        let mode = Mode::Idle;
        let mut island = Island::new(activities::geom(&mode, &st));
        island.set_floating(pill::on(st.settings.theme).then_some(pill::TOP_GAP));
        let clock = FrameClock::start(SendHwnd::new(hwnd), monitor.handle);
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let selftest = selftest_dir.map(selftest::SelfTest::new);
        let saved_settings = st.settings.clone();
        Ok(Self {
            hwnd,
            helper,
            gfx,
            st,
            island,
            mode,
            input: Input::default(),
            hits: Vec::new(),
            hovering: false,
            expanded: false,
            quick_hidden: false,
            drag_hover: false,
            text_focus: false,
            search_open: false,
            app_watch: None,
            file_watch: None,
            clip_watch: None,
            control_open: false,
            radio_watch: None,
            font_due: None,
            font_busy: false,
            prev_foreground: HWND::default(),
            monitor,
            settings_win: None,
            dock_windows: Vec::new(),
            dock_bin: None,
            dock_policy_dirty: true,
            dock_environment: (false, false, false, false),
            dock_guard: None,
            dock_tray: None,
            dock_tray_dirty: false,
            dock_pins: None,
            dock_pins_dirty: true,
            dock_keys: None,
            dock_keys_failed: false,
            switcher: None,
            switch_origin: HWND::default(),
            switch_history: Default::default(),
            dock_net: false,
            dock_net_last: None,
            dock_badges: Default::default(),
            dock_badge_counts: Default::default(),
            dock_badges_waiting: false,
            dock_badges_touched: HashSet::new(),
            dock_tried: false,
            clock,
            dock_only: false,
            sink,
            rx,
            services: None,
            glass: crate::glass::Glass::new(services::apps_use_light_theme()),
            in_selftest: selftest.is_some(),
            glass_moving: false,
            last_frame_t: 0.0,
            surface: Surface::default(),
            cx: 0.0,
            home_cx: 0.0,
            prev_canvas_px: None,
            mask: None,
            motion: None,
            motion_name: "morph",
            motions_logged: 0,
            hitch_logged_at: f64::NEG_INFINITY,
            trace: Vec::new(),
            dwm_at_start: None,
            log_queue: Vec::new(),
            capture_next: false,
            capture_rect: RECT::default(),
            fullscreen_hidden: false,
            fullscreen_on: false,
            volume_keys: false,
            fork_started: false,
            top_windows: Vec::new(),
            raises_left: 0,
            wake_at: None,
            covered_by: HashSet::new(),
            shown: false,
            stats_on: false,
            sysmon: None,
            sysmon_on: false,
            sysmon_rest: poni_core::sysmon::Rest::default(),
            oyenza_watch: false,
            today_watch: false,
            frames: None,
            game_pid: None,
            icon_wait: HashSet::new(),
            tray: None,
            taskbar_created_msg,
            selftest,
            exit_code: 0,
            saved_settings,
            settings_writable,
            store_writable,
            dbl_press: false,
            high_surrogate: None,
            wheel_acc: 0.0,
            wheel_t: 0.0,
            page_switch_t: 0.0,
            reduce_motion: crate::settings_host::animations_off(),
            locked: false,
            display_off: false,
            tray_retries: 0,
            outgoing: None,
            page_anim: None,
            hover_arm: None,
            collapse_due: false,
            left_at: f64::NEG_INFINITY,
            menu_open: false,
            phone: None,
            phone_offer: Vec::new(),
            pair_offer: None,
            laid_floating: false,
            laid_spot: None,
            grab: None,
            notify: None,
            pending_banner: None,
            banner_policy: Default::default(),
        })
    }

    fn start(&mut self) {
        self.layout_surface();
        let fake = self.selftest.is_some();
        if !fake { self.st.update.start(self.st.now); }
        self.select_font(false);
        self.st.power = services::power::query();
        services::power::register(self.helper);
        if !fake {
            self.services = Some(Services::start(&self.sink, self.hwnd, self.helper, &self.st.settings, self.oyenza_activity()));
            self.sync_top_watch();
            self.st.paired = self.services.as_ref().map(|s| paired_phones(s.pairs())).unwrap_or_default();
            self.sync_pair_offer();
            if self.st.settings.system_history_on() {
                self.start_sysmon();
            }
            // Clean up a crashed copy. Open the FPS trace only when a game
            // actually comes forward (or the user checks it in Settings).
            services::frames::stop_stale();
            // Ask Windows on first use if it hasn't recorded a decision yet.
            if self.st.notifications_on() {
                self.start_notify(true);
            }
            self.try_add_tray();
            services::power::register_session(self.helper);
        }
        if let Err(e) = dragdrop::register(self.hwnd, self.sink.clone()) {
            pwarn!("drop target registration failed: {e}");
        }
        // Refresh shelf thumbnails.
        for p in self.st.store.shelf.paths() {
            self.st.cmds.push(Command::LoadThumb(p));
        }
        self.schedule_minute_timer();
        if let Some(t) = self.selftest.as_mut() {
            t.begin(&mut self.st);
            unsafe { SetTimer(self.hwnd, TIMER_SELFTEST, 50, None) };
        }
        self.request_frame();
    }

    fn shutdown(&mut self) -> i32 {
        self.stop_notify();
        self.save_now();
        self.settings_win = None;
        self.dock_windows.clear();
        self.dock_bin = None;
        self.dock_keys = None;
        self.dock_tray = None;
        self.dock_guard = None;
        // Stops the frame count's trace session (it would outlive Poni).
        self.frames = None;
        self.volume_keys(false);
        self.glass.stop(self.hwnd, &mut self.gfx);
        if let Some(p) = self.phone.take() {
            p.stop();
        }
        if let Some(t) = self.tray.take() {
            t.remove();
        }
        if let Some(s) = self.services.take() {
            s.stop(self.helper);
        }
        dragdrop::revoke(self.hwnd);
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyWindow(self.helper);
        }
        self.exit_code
    }

    /// Leave the message loop. Never call DestroyWindow while the app is
    /// borrowed: WM_DESTROY would re-enter and be swallowed.
    fn quit(&mut self, code: i32) {
        self.exit_code = code;
        self.clock.set_active(false);
        unsafe { PostQuitMessage(code) };
    }

    fn update_start_pins(&mut self, pin: Option<dock_host::dock_start::StartPin>) {
        let options = &mut self.st.settings.dock_options;
        if let Some(pin) = pin {
            pin.toggle(options);
        } else {
            options.hidden_start_pins.clear();
        }
        self.sync_start_edits();
    }

    fn sync_start_edits(&mut self) {
        let options = &self.st.settings.dock_options;
        for dock in &mut self.dock_windows {
            dock.sync_start_pins(options);
        }
        self.save_settings();
        self.request_dock_frame();
    }

    fn request_dock_frame(&mut self) {
        if !self.clock.active() { self.dock_only = true; }
        self.clock.set_divisor(1);
        self.clock.set_active(true);
    }

    pub fn request_frame(&mut self) {
        self.dock_only = false;
        // A captured drag can start or resume while ambient effects run at
        // 20–30 Hz. Present the latest pointer sample on the next refresh.
        if self.input.down || self.input.released.is_some() {
            self.clock.set_divisor(1);
        }
        self.clock.set_active(true);
    }

    /// Switch the renderer to `dpi` and size the window for that scale.
    fn set_dpi(&mut self, dpi: u32) {
        self.gfx.set_dpi(dpi as f32);
        self.layout_surface();
    }

    /// Size and place the window once for the largest island (the widest,
    /// tallest expanded page plus spring overshoot). The island is drawn
    /// centred in it, so a morph never moves or resizes the window: the
    /// centre stays put and both edges glide at sub-pixel precision. Call at
    /// start and whenever the scale, the monitor or the expanded width changes.
    fn layout_surface(&mut self) {
        let tallest = PageKind::ALL.iter().map(|p| pages::content_height(*p, &self.st)).fold(0.0f32, f32::max);
        self.layout_surface_for(self.st.settings.expanded_width, pages::HEADER_H + tallest + pages::PAD);
        // The band Step aside watches follows the monitor and its scale.
        self.sync_top_watch();
    }

    /// Step aside on: have the full-screen watcher report the app windows
    /// at the top edge of the island's monitor, where the island hangs from
    /// (below a taskbar at the top). Off (always, since 0.2.6; the self-test
    /// still draws it): it looks at nothing, and nothing is under the island.
    fn sync_top_watch(&mut self) {
        let m = &self.monitor;
        let px = (TOP_BAND * self.gfx.scale()).ceil() as i32;
        let band = self.st.settings.step_aside.then(|| RECT { left: m.rect.left, top: m.top(), right: m.rect.right, bottom: m.top() + px });
        if band.is_none() {
            self.top_windows.clear();
        }
        if let Some(s) = &self.services {
            s.watch_top(band);
        }
    }

    /// Lay the window out for an island body up to `body_w`×`body_h` DIPs.
    fn layout_surface_for(&mut self, body_w: f32, body_h: f32) {
        let s = self.gfx.scale();
        let mon_w = self.monitor.rect.right - self.monitor.rect.left;
        let (w, h) = surface_size(&self.island, body_w, body_h, s, mon_w);
        let extra = (crate::island::aura_margin(self.st.settings.glow) * s).ceil() as i32;
        self.laid_floating = self.island.floating();
        self.place_surface(w + 2 * extra, h + extra);
    }

    /// Put the `w`×`h` px window at the top of the monitor: centred, or as
    /// near the spot the island was dragged to as the monitor allows. Past
    /// that the island goes the rest of the way inside the window
    /// (`place_island`).
    fn place_surface(&mut self, w: i32, h: i32) {
        let s = self.gfx.scale();
        let (left, mon_w) = (self.monitor.rect.left, self.monitor.rect.right - self.monitor.rect.left);
        self.laid_spot = self.st.settings.island_x;
        let (x, home) = match self.laid_spot {
            None => (left + (mon_w - w) / 2, w as f32 / 2.0 / s),
            Some(f) => {
                let at = left + (f * mon_w as f32).round() as i32;
                let x = spot::window_left(left, mon_w, w, at);
                (x, (at - x) as f32 / s)
            }
        };
        self.home_cx = home;
        let surface = Surface { x, y: self.monitor.top(), w, h };
        if surface != self.surface {
            self.surface = surface;
            self.prev_canvas_px = None;
            self.mask = None;
            if let Err(e) = self.gfx.set_surface(w, h) {
                pwarn!("window surface {w}x{h} failed: {e}");
            }
        }
        self.place_island();
    }

    /// The island's centre in the window this frame. In the middle, where
    /// it rests. Dragged towards an edge, moved in just enough to keep its
    /// outline (as wide as it is now) in the window: opening there, it
    /// grows away from the edge.
    fn place_island(&mut self) {
        self.cx = match self.laid_spot {
            None => self.home_cx,
            Some(_) => spot::fit_centre(self.home_cx, self.surface.w as f32 / self.gfx.scale(), self.island.current().w, self.island.side_room()),
        };
    }

    /// The spot along the top edge changed since the window was laid out
    /// (a drag, the menu's Move island to the centre, Reload settings): lay
    /// it out there. Called every frame; a layout only on that change.
    fn sync_spot(&mut self) {
        if self.st.settings.island_x != self.laid_spot {
            self.place_surface(self.surface.w, self.surface.h);
        }
    }

    /// Where a mouse message's point is on the screen, pixels across.
    fn screen_x(&self, lp: LPARAM) -> i32 {
        let mut pt = POINT { x: (lp.0 & 0xffff) as u16 as i16 as i32, y: ((lp.0 >> 16) & 0xffff) as u16 as i16 as i32 };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(self.hwnd, &mut pt);
        }
        pt.x
    }

    /// The pointer moved while pressing the closed island: once it has
    /// gone `spot::DRAG_SLOP` sideways, the island follows it along the top
    /// edge, as far as it stays on the screen, and back to the middle when
    /// it comes within `spot::SNAP` of it.
    fn drag_island(&mut self, lp: LPARAM) {
        let Some(g) = self.grab else { return };
        let s = self.gfx.scale();
        let dx = self.screen_x(lp) - g.from_px;
        if !g.moved {
            if (dx.abs() as f32) < spot::DRAG_SLOP * s {
                return;
            }
            pinfo!("island: dragged along the top edge");
            // No WM_SETCURSOR comes while the mouse is captured.
            unsafe {
                if let Ok(c) = LoadCursorW(None, IDC_SIZEWE) {
                    SetCursor(c);
                }
            }
        }
        self.grab = Some(Grab { moved: true, ..g });
        let mon_w = (self.monitor.rect.right - self.monitor.rect.left) as f32 / s;
        let centre = spot::fit_centre(g.centre + dx as f32 / s, mon_w, self.island.current().w, self.island.side_room());
        self.st.settings.island_x = spot::remember(centre, mon_w);
        self.sync_spot();
        self.request_frame();
    }

    /// A drag along the top edge ended: the island stays there (saved), and
    /// doesn't open under the pointer that just let go of it.
    fn dropped_island(&mut self) {
        self.cancel_hover();
        match self.st.settings.island_x {
            Some(x) => pinfo!("island: moved to {:.0} % across the screen", x * 100.0),
            None => pinfo!("island: back in the middle"),
        }
        self.save_settings();
    }

    /// The island started or stopped floating since the window was laid out
    /// (a theme switch into or out of Pill, the self-test picking its theme
    /// after start, or the outline docking at the edge after rising back to
    /// it): lay the window out again for the new room, grown for the gap and
    /// the shadow or given back, so Classic, Oyen and Glass keep exactly the
    /// window they start with and Pill gets its own. Called every frame
    /// after the island steps; a layout only on that change.
    fn sync_room(&mut self) {
        let floats = self.island.floating();
        if floats != self.laid_floating {
            self.layout_surface();
            let (w, h) = (self.surface.w, self.surface.h);
            self.log_queue.push(format!("island {}; window {w}x{h}", if floats { "floats below the top edge" } else { "hangs from the top edge" }));
        }
    }

    /// The island no longer fits the window (a target beyond the laid-out
    /// size, with room for its overshoot, or an outline past it): grow it.
    fn ensure_room(&mut self) {
        let g = self.island.current();
        let t = self.island.target();
        let (bw, bh) = ((t.w * OVERSHOOT).max(g.w), (t.h * OVERSHOOT).max(g.h));
        let s = self.gfx.scale();
        let need_w = ((bw + 2.0 * self.island.side_room()) * s).ceil() as i32;
        let need_h = ((bh + self.island.bottom_room() + self.island.top()) * s).ceil() as i32;
        if need_w > self.surface.w || need_h > self.surface.h {
            let tallest = PageKind::ALL.iter().map(|p| pages::content_height(*p, &self.st)).fold(0.0f32, f32::max);
            let body_h = (pages::HEADER_H + tallest + pages::PAD).max(bh / OVERSHOOT * 1.1);
            pinfo!("island outgrew the window; growing it to fit {bw:.0}x{bh:.0} DIP");
            self.layout_surface_for(self.st.settings.expanded_width.max(bw / OVERSHOOT * 1.1), body_h);
        }
    }

    /// Add the tray icon; Explorer can be busy at logon, so retry a few times.
    fn try_add_tray(&mut self) {
        if self.tray.is_some() {
            return;
        }
        match Tray::add(self.helper) {
            Ok(t) => {
                self.tray = Some(t);
                self.tray_retries = 0;
            }
            Err(e) => {
                self.tray_retries += 1;
                if self.tray_retries <= 15 {
                    pwarn!("tray icon failed ({e}); retry {} in 2 s", self.tray_retries);
                    unsafe {
                        SetTimer(self.hwnd, TIMER_TRAY, 2000, None);
                    }
                } else {
                    pwarn!("tray icon failed ({e}); giving up");
                }
            }
        }
    }

    fn settings_file(&mut self, file: PathBuf, restore: bool) -> std::io::Result<PathBuf> {
        if !settings_host::valid_backup(&self.st.settings) {
            return Err(std::io::Error::other("Unsupported font or pinned app in the current settings"));
        }
        let path = paths::settings_path();
        if !restore {
            let target = settings_host::backup_location(&file);
            for live in [&path, &paths::store_path()] {
                if settings_host::backup_location(live).as_os_str().eq_ignore_ascii_case(target.as_os_str()) {
                    return Err(std::io::Error::other("Choose a file outside the active Oyenza configuration"));
                }
            }
            poni_core::backup::export_to(&file, &self.st.settings)?;
            return Ok(file);
        }
        if !self.settings_writable || parse_json::<Settings>(&std::fs::read_to_string(&path)?).map_err(std::io::Error::other)?.sanitized() != self.saved_settings {
            return Err(std::io::Error::other("Reload settings before restoring"));
        }
        let (next, backup) = poni_core::backup::restore(&path, &file, &self.st.settings, settings_host::valid_backup)?;
        let before = std::mem::replace(&mut self.st.settings, next);
        if before.dock_options.added_start_pins != self.st.settings.dock_options.added_start_pins {
            dock_host::dock_start::invalidate();
        }
        self.saved_settings = self.st.settings.clone();
        self.settings_changed(&before);
        self.dock_pins_dirty = true;
        self.request_frame();
        Ok(backup)
    }

    /// Write settings only when they changed and the file is safe to overwrite.
    fn save_settings(&mut self) {
        if self.st.settings == self.saved_settings {
            return;
        }
        if !self.settings_writable {
            pwarn!("settings.json couldn't be read at start; not overwriting it");
            return;
        }
        match save_json_atomic(&paths::settings_path(), &self.st.settings) {
            Ok(()) => self.saved_settings = self.st.settings.clone(),
            Err(e) => pwarn!("saving settings failed: {e}"),
        }
    }

    /// A click on the closed island (pressed and let go without dragging
    /// it): a notice jumps to its page or app, the download pill to its
    /// page, and the island opens.
    fn open_from_press(&mut self) {
        // Clicking a notice jumps to its page (a new version's
        // may be waiting under a volume change or a game's readout).
        let shown = self.mode == Mode::Notice;
        // Another app's notification opens that app instead.
        let mut opened = false;
        if let Some(n) = self.st.notice.take_if(|_| shown) {
            match n.action {
                Some(NoticeAction::OpenPage(p)) => self.st.page = p,
                Some(NoticeAction::OpenUpdate) => self.st.open_update(),
                Some(NoticeAction::StartFocus) => {
                    self.st.page = PageKind::Focus;
                    if !self.st.pomodoro.is_active() {
                        self.st.pomodoro.start(self.st.now);
                    }
                }
                Some(NoticeAction::OpenNotification(id)) => {
                    self.open_notification(id);
                    opened = true;
                }
                None => {}
            }
        }
        self.st.hud = None;
        if !opened {
            self.expand();
        }
    }

    fn release_mouse(&mut self) {
        self.input.down = false;
        self.input.pressed_id = None;
        unsafe {
            let _ = ReleaseCapture();
        }
    }

    // ------------------------------------------------------------ messages

    fn handle_island(&mut self, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        if let Some(reply) = game_mouse_reply(self.mode, msg) {
            return Some(reply);
        }
        // A move or second click on the retreating header should not undo Hide.
        if self.quick_hidden && self.grab.is_none() && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
            let p = self.mouse_dip(lp);
            let strip = activities::geom(&Mode::Aside, &self.st);
            if (p.x - self.cx).abs() > strip.w * 0.5 || p.y > strip.h.max(8.0) {
                self.cancel_hover();
                self.hovering = false;
                return Some(LRESULT(0));
            }
        }
        match msg {
            WM_APP_FRAME => {
                // Clear `pending` after the frame so a slow frame can't keep the
                // queue permanently non-empty (which starves WM_TIMER).
                let tick = self.clock.tick();
                // Share the existing vblank source. A dock-only transition needn't
                // draw the island or run its service synchronization on every refresh.
                if !self.dock_only { self.frame(deferred, Some(tick)); }
                let watched = !self.locked && !self.display_off && !self.st.power.saver;
                let mut again = self.switcher.as_mut().is_some_and(|p| p.advance_switch(tick.period as f32, watched));
                let mut music = false;
                let mut tray_layout_changed = false;
                for dock in &mut self.dock_windows {
                    if watched && !self.reduce_motion { music |= dock.music_tick(tick.vblank); }
                    let expanded = dock.tray_expanded();
                    again |= dock.animate_at(watched, tick.vblank, tick.period);
                    if let Some(preview) = &mut dock.preview {
                        again |= preview.advance_dock(tick.period as f32, watched && !self.reduce_motion);
                    }
                    tray_layout_changed |= expanded != dock.tray_expanded();
                    if let Some(menu) = &mut dock.menu {
                        again |= menu.advance(watched, tick.vblank, tick.period);
                        if menu.closed() {
                            dock.menu = None;
                            // A dock-only frame may be the last one. Restore fullscreen
                            // hiding immediately even when the pointer stays on the bar.
                            dock.update_policy(self.locked || self.display_off, dock.monitor().handle == self.monitor.handle && self.fullscreen_on);
                            unsafe { SetTimer(dock.hwnd, 3, 250, None); }
                        }
                    }
                }
                if self.app_watch.is_some() && !self.search_open && !self.start_visible() {
                    self.app_watch = None;
                }
                if tray_layout_changed {
                    if let Some(tray) = &self.dock_tray {
                        tray.set_rects(self.dock_windows.iter().flat_map(|d| d.tray_rects()).collect());
                    }
                }
                if again {
                    self.request_dock_frame();
                } else if music && (self.dock_only || !self.clock.active()) {
                    self.dock_only = true;
                    self.clock.set_divisor(ambient_divisor(self.clock.nominal_hz(), 30.0));
                    self.clock.set_active(true);
                } else if self.dock_only {
                    self.dock_only = false;
                    self.clock.set_active(false);
                }
                self.clock.frame_handled();
                Some(LRESULT(0))
            }
            WM_APP_EVENT => {
                while let Ok(ev) = self.rx.try_recv() {
                    self.on_event(ev);
                }
                Some(LRESULT(0))
            }
            WM_CLIPBOARDUPDATE => {
                // The clipboard may be written before Windows commits history.
                // HistoryChanged normally cancels this one-shot fallback.
                if self.clipboard_open() { unsafe { SetTimer(self.hwnd, TIMER_CLIPS, 140, None); } }
                Some(LRESULT(0))
            }
            APPS_CHANGED | FILES_CHANGED => {
                // Let a shortcut rename or an installer burst settle. Windows
                // Search needs a little longer to index a newly created file.
                let (timer, delay) = if msg == APPS_CHANGED { (TIMER_APPS, 90) } else { (TIMER_FILES, 350) };
                unsafe { SetTimer(self.hwnd, timer, delay, None); }
                Some(LRESULT(0))
            }
            WM_TIMER => {
                self.on_timer(wp.0);
                Some(LRESULT(0))
            }
            WM_MOUSEMOVE => {
                if self.st.game.active && !self.expanded && self.grab.is_none() {
                    return Some(LRESULT(0));
                }
                let p = self.mouse_dip(lp);
                if self.grab.is_some() {
                    self.input.mouse = Some(p);
                    self.drag_island(lp);
                    return Some(LRESULT(0));
                }
                if pill::diorama::slide(p.x, clock::mono()) {
                    // The glass ball in hand follows the pointer (captured, so anywhere).
                    self.input.mouse = Some(p);
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                if self.over_stale_mask(p) {
                    // The pointer is over a part of the hit mask the outline
                    // already left: it isn't on the island.
                    if self.hovering {
                        self.hovering = false;
                        self.input.mouse = None;
                        self.cancel_hover();
                        self.pointer_left();
                        self.request_frame();
                    }
                    return Some(LRESULT(0));
                }
                self.input.mouse = Some(p);
                if !self.hovering {
                    self.hovering = true;
                    self.collapse_due = false;
                    self.pro_back();
                    unsafe {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                        let _ = KillTimer(self.hwnd, TIMER_COLLAPSE);
                    }
                    if !self.expanded && !self.st.game.active && clock::mono() - self.left_at < REOPEN_S {
                        // Back onto the island while it is still closing.
                        self.expand();
                    } else if !self.expanded {
                        self.arm_hover(p);
                    }
                } else if let Some(p0) = self.hover_arm.filter(|_| !self.expanded) {
                    // Dwell: moving on restarts the wait, so brushing past on
                    // the way to a tab or title bar doesn't open the island.
                    if (p.x - p0.x).hypot(p.y - p0.y) > DWELL_SLOP {
                        self.arm_hover(p);
                    }
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                self.hovering = false;
                self.input.mouse = None;
                self.cancel_hover();
                self.pointer_left();
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let p = self.mouse_dip(lp);
                if self.over_shadow(p) {
                    // A press on the floating pill's shadow (software renderer): not the island.
                    return Some(LRESULT(0));
                }
                self.dbl_press = msg == WM_LBUTTONDBLCLK;
                self.input.mouse = Some(p);
                self.input.down = true;
                self.input.just_pressed = true;
                self.input.press_pos = Some(p);
                self.input.pressed_id = self.hit_at(p).map(|h| h.id);
                unsafe { SetCapture(self.hwnd) };
                if !self.expanded {
                    let inline = self.st.notice.as_ref().and_then(|n| n.inline).filter(|_| self.input.pressed_id == Some(wid("notice.act")));
                    if let Some(a) = inline {
                        // The notice's inline pill acts in place without
                        // expanding. The press is consumed here, so the
                        // release can't click the pill a second time.
                        self.input.pressed_id = None;
                        self.run_inline_action(a);
                    } else if self.input.pressed_id == Some(wid(pill::diorama::BALL_ID)) {
                        // Diorama's glass ball: in hand until the button comes
                        // up, sliding with the pointer; the island neither
                        // opens nor moves.
                        self.input.pressed_id = None;
                        pill::diorama::grab(&self.st, p.x);
                        self.cancel_hover();
                    } else {
                        // Opens when the button comes up (`open_from_press`),
                        // unless the pointer moves sideways first: then it
                        // drags the island along the top edge (`drag_island`).
                        let centre = (self.surface.x - self.monitor.rect.left) as f32 / self.gfx.scale() + self.cx;
                        self.grab = Some(Grab { from_px: self.screen_x(lp), centre, moved: false });
                        // Held still on it, it doesn't open by itself either.
                        self.cancel_hover();
                    }
                } else if self.text_focus && self.input.pressed_id != self.input.focused {
                    self.blur_text();
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                if pill::diorama::let_go(&self.st, clock::mono()) {
                    // The ball rolls on to its end; the island stays closed under the pointer.
                    self.input.pressed_id = None;
                    self.cancel_hover();
                }
                if let Some(g) = self.grab.take() {
                    // What the closed island showed under the press doesn't click.
                    self.input.pressed_id = None;
                    if g.moved {
                        self.dropped_island();
                    } else {
                        self.open_from_press();
                    }
                }
                let p = self.mouse_dip(lp);
                self.input.mouse = Some(p);
                let hit = self.hit_at(p).map(|h| h.id);
                if let (Some(pid), Some(h)) = (self.input.pressed_id, hit) {
                    // The second press of a double-click doesn't click again
                    // (no double toggles / double opens).
                    if pid == h && !self.dbl_press {
                        self.input.clicked = Some((h, MouseButton::Left));
                    }
                }
                if self.input.down {
                    self.input.released = self.input.pressed_id.map(|id| (id, p));
                }
                self.dbl_press = false;
                self.release_mouse();
                if !self.hovering_inside(p) {
                    self.input.mouse = None;
                }
                if !self.hovering {
                    // Released outside after a press inside (a slider drag).
                    self.pointer_left();
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_CAPTURECHANGED_ => {
                // Capture taken by someone else mid-press: drop the stale press
                // (a drag leaves the island where it got to).
                if lp.0 != self.hwnd.0 as isize && self.grab.take().is_some_and(|g| g.moved) {
                    self.dropped_island();
                }
                if lp.0 != self.hwnd.0 as isize && pill::diorama::let_go(&self.st, clock::mono()) {
                    self.request_frame();
                }
                if lp.0 != self.hwnd.0 as isize && (self.input.down || self.input.pressed_id.is_some()) {
                    self.input.cancel_press();
                    if !self.hovering {
                        self.pointer_left();
                    }
                    self.request_frame();
                }
                Some(LRESULT(0))
            }
            WM_SYSCOMMAND if (wp.0 & 0xFFF0) == SC_CLOSE as usize => {
                // Alt+F4 while typing in a field just closes the island, not the app.
                self.blur_text();
                self.collapse();
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                let p = self.mouse_dip(lp);
                if self.over_shadow(p) {
                    return Some(LRESULT(0));
                }
                match self.hit_at(p) {
                    Some(h) => self.input.clicked = Some((h.id, MouseButton::Right)),
                    None => {
                        let mut pt = POINT::default();
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                        }
                        deferred.push(Deferred::Menu(pt));
                    }
                }
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp.0 >> 16) & 0xffff) as u16 as i16 as f32 / WHEEL_DELTA as f32;
                self.input.wheel += delta;
                self.request_frame();
                Some(LRESULT(0))
            }
            WM_SETCURSOR => {
                let kind = self.input.mouse.and_then(|p| self.hit_at(p)).map(|h| h.cursor).unwrap_or(CursorKind::Arrow);
                unsafe {
                    let id = match kind {
                        CursorKind::Arrow => IDC_ARROW,
                        CursorKind::Hand => IDC_HAND,
                        CursorKind::Text => IDC_IBEAM,
                    };
                    if let Ok(c) = LoadCursorW(None, id) {
                        SetCursor(c);
                    }
                }
                Some(LRESULT(1))
            }
            WM_MOUSEACTIVATE => Some(LRESULT(if self.text_focus { MA_ACTIVATE as isize } else { MA_NOACTIVATE as isize })),
            WM_CHAR => {
                if self.text_focus {
                    let c = typed_char(wp, &mut self.high_surrogate);
                    if let Some(c) = c.filter(|c| !c.is_control()) {
                        self.input.keys.push(KeyInput::Char(c));
                        self.request_frame();
                    }
                }
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                if self.text_focus {
                    edit_key(self.hwnd, wp, &mut self.input.keys);
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                None
            }
            WM_ACTIVATE => {
                if (wp.0 & 0xffff) as u32 == WA_INACTIVE && self.text_focus {
                    self.text_focus = false;
                    self.input.focused = None;
                    self.set_noactivate(true);
                    self.maybe_schedule_collapse();
                    self.request_frame();
                }
                None
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                self.refresh_monitor();
                if msg == WM_SETTINGCHANGE {
                    self.reduce_motion = crate::settings_host::animations_off();
                    self.glass.app_light = services::apps_use_light_theme();
                    for dock in &mut self.dock_windows { dock.refresh_effects(); }
                }
                if msg == WM_SETTINGCHANGE && self.st.settings.theme == Theme::Glass {
                    self.st.accent = theme_accent(Theme::Glass);
                } else if msg == WM_SETTINGCHANGE && poni_core::look::of(self.st.settings.theme).accent.is_none() {
                    if let Some(a) = services::system_accent() {
                        self.st.accent = a;
                    }
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.quit(0);
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_helper(&mut self, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        if msg == self.taskbar_created_msg && msg != 0 {
            // Explorer owns the shell change registration.
            self.app_watch = None;
            self.file_watch = None;
            self.search_open = false;
            self.dock_bin = None;
            self.request_frame();
            if let Some(guard) = &mut self.dock_guard { guard.explorer_restarted(); }
            if let Some(tray) = &self.dock_tray { tray.ensure_first(); tray.adopt_missing_later(); }
            if let Some(t) = self.tray.take() {
                t.remove();
            }
            self.tray_retries = 0;
            self.try_add_tray();
            if let Some(s) = self.services.as_ref() {
                s.on_taskbar_created();
            }
            // A restarted Explorer puts its taskbar at the top of the topmost band.
            self.start_raises();
            return Some(LRESULT(0));
        }
        match msg {
            WM_APP_TRAY => {
                let ev = (lp.0 & 0xffff) as u32;
                match ev {
                    WM_LBUTTONUP => {
                        if self.expanded {
                            self.collapse();
                        } else {
                            self.expand();
                        }
                        self.request_frame();
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        let mut pt = POINT::default();
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                        }
                        deferred.push(Deferred::Menu(pt));
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_APP_APPBAR => {
                if let Some(s) = self.services.as_ref() {
                    if let Some(fs) = s.on_appbar_message(wp, lp, self.monitor.handle) {
                        self.on_event(AppEvent::Fullscreen(fs));
                    }
                }
                Some(LRESULT(0))
            }
            WM_POWERBROADCAST => {
                if let Some(on) = services::power::display_state_change(wp, lp) {
                    self.display_off = !on;
                    self.sync_banners(false);
                }
                let p = services::power::query();
                self.on_event(AppEvent::Power(p));
                self.tell_oyenza_activity();
                self.tell_sysmon_rest();
                self.request_frame();
                Some(LRESULT(1))
            }
            WM_WTSSESSION_CHANGE_ => {
                match wp.0 {
                    WTS_SESSION_LOCK_ => self.locked = true,
                    WTS_SESSION_UNLOCK_ => self.locked = false,
                    _ => {}
                }
                self.sync_banners(false);
                self.tell_oyenza_activity();
                self.tell_sysmon_rest();
                self.request_frame();
                Some(LRESULT(0))
            }
            dock_host::dock_bin::CHANGED => {
                if let Some(bin)=&mut self.dock_bin { bin.refresh(self.sink.clone()); }
                Some(LRESULT(0))
            }
            crate::events::WM_APP_SWITCH => {
                self.switch_key(wp.0);
                Some(LRESULT(0))
            }
            crate::events::WM_APP_CLIPS => {
                if !self.locked && !self.display_off && self.st.settings.dock_options.win_v && !self.st.tab_hidden(PageKind::Clipboard) {
                    if self.expanded && self.st.page == PageKind::Clipboard { self.collapse(); self.request_frame(); }
                    else { self.open_dock_page(PageKind::Clipboard); }
                }
                Some(LRESULT(0))
            }
            crate::events::WM_APP_DOCK_START => {
                let mut pt = POINT::default();
                unsafe { let _ = GetCursorPos(&mut pt); }
                let docks = &self.dock_windows;
                let index = docks.iter().position(|d| d.menu.as_ref().is_some_and(|m| m.is_start()))
                    .or_else(|| docks.iter().position(|d| {
                        let r = d.monitor().rect;
                        d.can_start() && (r.left..r.right).contains(&pt.x) && (r.top..r.bottom).contains(&pt.y)
                    })).or_else(|| docks.iter().position(|d| d.can_start()));
                if let Some(i) = index.filter(|_| !self.locked && !self.display_off) {
                    if matches!(self.dock_windows[i].toggle_start(), dock_host::Action::LoadStart) {
                        self.sync_search_watch();
                        dock_host::dock_start::refresh(self.sink.clone(), &self.st.settings.dock_options);
                    }
                    self.request_dock_frame();
                }
                Some(LRESULT(0))
            }
            crate::events::WM_APP_DOCK_NUMBER => {
                if let Some(d) = self.dock_windows.iter_mut().find(|d| d.monitor().handle == self.monitor.handle) {
                    d.open_number(wp.0, lp.0 != 0);
                } else if let Some(d) = self.dock_windows.first_mut() { d.open_number(wp.0, lp.0 != 0); }
                Some(LRESULT(0))
            }
            WM_HOTKEY if (0xAD..=0xAF).contains(&wp.0) => {
                use services::control::{self, Cmd};
                control::start(self.sink.clone());
                control::send(match wp.0 {
                    0xAD => Cmd::ToggleMute,
                    0xAE => Cmd::Step(false),
                    _ => Cmd::Step(true),
                });
                return Some(LRESULT(0));
            }
            WM_HOTKEY if wp.0 == HOTKEY_SEARCH as usize => {
                self.open_dock_page(PageKind::Search);
                Some(LRESULT(0))
            }
            WM_QUERYENDSESSION => Some(LRESULT(1)),
            WM_ENDSESSION => {
                self.save_now();
                // Windows ends Poni without shutdown(): stop the frame count's
                // trace session now, or it would outlive the sign-in.
                if wp.0 != 0 {
                    self.stop_notify();
                    self.frames = None;
                }
                Some(LRESULT(0))
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                if msg == WM_DISPLAYCHANGE { self.dock_tried = false; }
                self.refresh_monitor();
                None
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------ the Settings window

    /// Advanced settings (the Settings page's last row, the menu's
    /// Advanced settings…): the island closes and the window opens, so the
    /// open island never sits over it.
    fn show_settings(&mut self, deferred: &mut Vec<Deferred>) {
        self.collapse();
        self.open_settings_window(None, deferred);
    }

    /// Open the Settings window on `section` (General when it opens), or
    /// bring it forward, on that section when one is given.
    fn open_settings_window(&mut self, section: Option<Section>, deferred: &mut Vec<Deferred>) {
        match self.settings_win.as_mut() {
            Some(w) => {
                if let Some(s) = section {
                    w.view.show_section(s);
                }
                w.raise();
            }
            None => match SettingsWindow::new(self.monitor.work, self.gfx.dpi.round() as u32, section.unwrap_or(Section::General)) {
                Ok(w) => {
                    pinfo!("settings window: open");
                    self.settings_win = Some(w);
                    // Start with Windows is read off the UI thread; its answer draws the switch.
                    crate::autostart::report(self.sink.clone(), None);
                }
                Err(e) => {
                    pwarn!("settings window: couldn't open it ({e})");
                    return;
                }
            },
        }
        self.paint_settings(deferred);
    }

    /// Close it: the window, its renderer and its pixels go.
    fn close_settings_window(&mut self) {
        if self.settings_win.take().is_some() {
            pinfo!("settings window: closed");
        }
    }

    /// Draw the Settings window, run what its clicks asked for and draw it
    /// again with the result (a few times at most).
    fn paint_settings(&mut self, deferred: &mut Vec<Deferred>) {
        for _ in 0..4 {
            self.st.now = self.st.now.max(clock::mono());
            let now = self.st.now;
            let Some(w) = self.settings_win.as_mut() else { return };
            let out = w.paint(&mut self.st, now, None, false);
            if out.close {
                self.close_settings_window();
                return;
            }
            let ran = !self.st.cmds.is_empty();
            if ran {
                self.run_commands(deferred);
                self.request_frame();
            }
            let dirty = self.settings_win.as_ref().is_some_and(|w| w.view.dirty);
            if !(out.again || ran || dirty) {
                break;
            }
        }
        // A switch sliding, a highlight gliding: the next frames come from the clock.
        if self.settings_moving() {
            self.request_frame();
        }
    }

    /// Draw the Settings window on this frame when something in it changed
    /// (all of it), or still glides (only what moves).
    fn paint_settings_if_dirty(&mut self, deferred: &mut Vec<Deferred>) {
        let Some(w) = self.settings_win.as_ref() else { return };
        if w.view.dirty {
            self.paint_settings(deferred);
        } else if w.view.moving {
            self.st.now = self.st.now.max(clock::mono());
            let now = self.st.now;
            if let Some(w) = self.settings_win.as_mut() {
                let only = w.view.next_clip();
                let _ = w.paint(&mut self.st, now, only, false);
            }
        }
    }

    /// Something in the Settings window glides: the frame clock keeps
    /// ticking at the display's rate until it has arrived.
    fn settings_moving(&self) -> bool {
        self.settings_win.as_ref().is_some_and(|w| w.view.moving)
    }

    fn switch_key(&mut self, key: usize) {
        if self.locked || self.display_off || !self.st.settings.dock_options.alt_tab { return; }
        if key == 0 {
            self.finish_switch(true);
            return;
        }
        if let Some(p) = &mut self.switcher {
            p.move_by(if key == 2 { -1 } else { 1 });
        } else {
            let fg = unsafe { GetForegroundWindow() };
            self.switch_origin = self.switch_history.foreground(fg, clock::mono());
            self.switcher = crate::dock_preview::Preview::switcher(key == 2, self.st.accent, self.switch_origin, &mut self.switch_history);
        }
        self.request_dock_frame();
    }

    fn finish_switch(&mut self, commit: bool) {
        let Some(p) = self.switcher.take() else { return };
        let target = if commit { p.selected().unwrap_or(self.switch_origin) } else { self.switch_origin };
        // Hand off focus while we still own the foreground. Destroying the
        // picker first lets Windows activate an unrelated topmost window.
        unsafe {
            if IsWindow(target).as_bool() {
                if IsIconic(target).as_bool() { let _ = ShowWindow(target, SW_RESTORE); }
                if SetForegroundWindow(target).as_bool() {
                    self.switch_history.activated(self.switch_origin, target, clock::mono());
                }
            }
        }
        drop(p);
        self.dock_policy_dirty = true;
        self.request_frame();
    }

    /// The dock's shell events and pointer actions. Dock buttons open the
    /// existing island pages rather than a second set of flyouts.
    fn handle_dock_window(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        if let Some(p) = self.switcher.as_mut().filter(|p| p.hwnd == hwnd) {
            match msg {
                WM_PAINT => p.paint(),
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_ACTIVATE if wp.0 & 0xffff == 0 => {
                    self.switcher = None;
                    self.dock_policy_dirty = true;
                    self.request_frame();
                }
                WM_CLOSE | WM_CANCELMODE => self.finish_switch(false),
                WM_TIMER if wp.0 == 1 => {
                    unsafe { let _ = KillTimer(hwnd, 1); }
                    p.prune_closed();
                }
                WM_KEYDOWN | WM_SYSKEYDOWN => match wp.0 {
                    0x1b => self.finish_switch(false),
                    0x0d => self.finish_switch(true),
                    0x2e if lp.0 & (1 << 30) == 0 => p.close_selected(),
                    0x25 | 0x26 => p.move_by(-1),
                    0x27 | 0x28 => p.move_by(1),
                    _ => {}
                },
                WM_CHAR | WM_SYSCHAR => p.type_filter(wp.0 as u32),
                WM_MOUSEWHEEL => p.move_by(if ((wp.0 >> 16) as i16) < 0 { 1 } else { -1 }),
                WM_MOUSEMOVE | WM_LBUTTONUP => {
                    if let Some(commit) = p.switch_point(lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32, msg == WM_LBUTTONUP) {
                        self.finish_switch(commit);
                    }
                }
                _ => return None,
            }
            if msg != WM_PAINT { self.request_dock_frame(); }
            return Some(LRESULT(0));
        }
        let d = self.dock_windows.iter_mut().find(|d| d.hwnd == hwnd || d.menu.as_ref().is_some_and(|m| m.owns(hwnd)) || d.preview.as_ref().is_some_and(|p| p.hwnd == hwnd))?;
        let xy = |lp: LPARAM| ((lp.0 & 0xffff) as u16 as i16 as i32, ((lp.0 >> 16) & 0xffff) as u16 as i16 as i32);
        if let Some(preview) = d.preview.as_mut().filter(|p| p.hwnd == hwnd) {
            match msg {
                WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
                WM_PAINT => { preview.paint(); return Some(LRESULT(0)); }
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_MOUSEWHEEL => {
                    preview.scroll(((wp.0 >> 16) as u16 as i16) < 0);
                    return Some(LRESULT(0));
                }
                WM_MOUSEMOVE => {
                    let (x,y) = xy(lp);
                    preview.point(x,y);
                    if !preview.tracking {
                        preview.cancel_dwell();
                        unsafe { let _ = KillTimer(d.hwnd, 3); }
                        preview.tracking = true;
                        unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 }); }
                    }
                    return Some(LRESULT(0));
                }
                WM_MOUSELEAVE => {
                    preview.cancel_press();
                    preview.point(-1,-1);
                    preview.tracking = false;
                    unsafe { SetTimer(d.hwnd, 3, 350, None); }
                    return Some(LRESULT(0));
                }
                WM_CANCELMODE | WM_CAPTURECHANGED => { preview.cancel_press(); return Some(LRESULT(0)); }
                WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
                    let (x,y) = xy(lp);
                    preview.press(x,y,msg == WM_MBUTTONDOWN);
                    return Some(LRESULT(0));
                }
                WM_LBUTTONUP | WM_MBUTTONUP => {
                    let (x,y) = xy(lp);
                    if preview.select(x,y,msg == WM_MBUTTONUP) {
                        d.preview = None;
                        d.hover_changed(None, false);
                        unsafe { SetTimer(d.hwnd, 3, 300, None); }
                    }
                    return Some(LRESULT(0));
                }
                _ => return None,
            }
        }
        if msg == d.appbar_message && msg != 0 {
            if wp.0 as u32 == windows::Win32::UI::Shell::ABN_POSCHANGED { d.appbar_changed(); }
            return Some(LRESULT(0));
        }
        if msg == d.shell_message && msg != 0 {
            // Coalesce a burst of shell events into one task-list refresh.
            // This one-shot timer exists only after a shell event.
            let event = wp.0 as u32 & 0x7fff;
            // Explorer can regain the first Shell_TrayWnd after a shell change.
            // Restore the receiver before a new app registers its tray icon.
            if matches!(event, HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED) && !self.locked && !self.display_off && !self.st.power.saver {
                if let Some(tray) = &self.dock_tray {
                    if tray.ensure_first() { tray.adopt_missing_later(); }
                }
            }
            if !d.shell_refresh_pending && !self.locked && !self.display_off && !self.st.power.saver
                && matches!(event, HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED | HSHELL_WINDOWACTIVATED | HSHELL_REDRAW | HSHELL_WINDOWREPLACED | HSHELL_WINDOWREPLACING | HSHELL_MONITORCHANGED) {
                d.shell_refresh_pending = true;
                unsafe { SetTimer(hwnd, 1, 32, None); }
            }
            return Some(LRESULT(0));
        }
        let action = if let Some(root) = d.menu.as_mut().filter(|m| m.owns(hwnd)) {
            // The command flyout never steals activation. Start keeps focus
            // and routes keyboard input to it until dismissed.
            if root.child.is_some() {
                if hwnd != root.hwnd && msg == WM_MOUSEACTIVATE {
                    return Some(LRESULT(MA_NOACTIVATE as isize));
                }
                if msg == WM_KEYDOWN && matches!(wp.0, 0x1B | 0x25 | 0x27) {
                    if lp.0 & (1 << 30) == 0 && root.context_arrow(wp.0 == 0x27) {
                        if let dock_host::Action::WindowsCommand(commands,cmd) = d.choose_menu() {
                            deferred.push(Deferred::DockCommand(commands,cmd));
                        }
                    }
                    return Some(LRESULT(0));
                }
                if hwnd == root.hwnd && matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP)
                    || hwnd != root.hwnd && matches!(msg, WM_CLOSE | WM_CANCELMODE | WM_RBUTTONUP) {
                    root.child = None;
                    return Some(LRESULT(0));
                }
                if hwnd == root.hwnd && matches!(msg, WM_MOUSEMOVE | WM_MOUSELEAVE) {
                    if msg == WM_MOUSELEAVE { root.tracking = false; }
                    return Some(LRESULT(0));
                }
            }
            let menu = if hwnd != root.hwnd || (root.child.is_some() && matches!(msg, WM_KEYDOWN | WM_MOUSEWHEEL)) {
                root.child.as_mut().unwrap().as_mut()
            } else { root };
            if msg == WM_LBUTTONUP && menu.cancelled_start_release() {
                menu.resume_start_refresh();
                return Some(LRESULT(0));
            }
            if menu.dragging_start() {
                let (x, y) = xy(lp);
                match msg {
                    WM_MOUSEMOVE => {
                        menu.move_start_drag(x, y);
                        self.request_dock_frame();
                        return Some(LRESULT(0));
                    }
                    WM_LBUTTONUP => {
                        let mut options = self.st.settings.dock_options.clone();
                        let dragged = menu.end_start_drag(x, y, &mut options);
                        unsafe { let _ = ReleaseCapture(); }
                        if dragged {
                            if options != self.st.settings.dock_options {
                                self.st.settings.dock_options = options;
                                self.sync_start_edits();
                            } else {
                                menu.resume_start_refresh();
                            }
                            return Some(LRESULT(0));
                        }
                    }
                    WM_CAPTURECHANGED | WM_CANCELMODE | WM_CLOSE | WM_ACTIVATE | WM_RBUTTONDOWN | WM_KEYDOWN => {
                        menu.cancel_start_drag();
                        unsafe { if GetCapture() == hwnd { let _ = ReleaseCapture(); } }
                        if msg == WM_KEYDOWN && wp.0 == VK_ESCAPE.0 as usize { return Some(LRESULT(0)); }
                    }
                    WM_MOUSELEAVE => { menu.tracking = false; return Some(LRESULT(0)); }
                    WM_MOUSEWHEEL => {
                        menu.scroll((wp.0 >> 16) as u16 as i16);
                        self.request_dock_frame();
                        return Some(LRESULT(0));
                    }
                    _ => {}
                }
            }
            if menu.folder_closing() && matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_KEYDOWN) {
                return Some(LRESULT(0));
            }
            if menu.closing() {
                return match msg {
                    WM_CLOSE | WM_CANCELMODE | WM_LBUTTONUP | WM_RBUTTONUP | WM_KEYDOWN | WM_MOUSEMOVE => Some(LRESULT(0)),
                    _ => None,
                };
            }
            match msg {
                WM_ACTIVATE if (wp.0 & 0xffff) as u32 == WA_INACTIVE => {
                    unsafe { let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)); }
                    return Some(LRESULT(0));
                }
                WM_CLOSE | WM_CANCELMODE if menu.is_start() => {
                    menu.toggle();
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                    // Hold the hit target still between press and release.
                    menu.stop_scroll();
                    let (x, y) = xy(lp);
                    if msg == WM_LBUTTONDOWN && menu.begin_start_drag(x, y) {
                        unsafe { SetCapture(hwnd); }
                        self.request_dock_frame();
                        return Some(LRESULT(0));
                    }
                    return None;
                }
                WM_KEYDOWN if wp.0 == VK_F2.0 as usize && menu.in_folder() => {
                    menu.edit_folder(0);
                    return Some(LRESULT(0));
                }
                WM_KEYDOWN if wp.0 == VK_V.0 as usize && menu.accepts_start_text() && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 => {
                    if let Some(text) = services::clipboard::read_text(hwnd) { menu.paste_start(&text); }
                    return Some(LRESULT(0));
                }
                WM_CHAR if menu.start_char(wp.0 as u32) => return Some(LRESULT(0)),
                WM_KEYDOWN if menu.editing_folder() => {
                    match VIRTUAL_KEY(wp.0 as u16) {
                        VK_ESCAPE => { menu.finish_folder_edit(false); }
                        VK_LEFT => menu.edit_folder(-1),
                        VK_RIGHT => menu.edit_folder(1),
                        VK_RETURN if lp.0 & (1 << 30) == 0 => {
                            if let Some(slots) = menu.finish_folder_edit(true) {
                                self.st.settings.dock_options.start_slots = slots;
                                self.sync_start_edits();
                            }
                        }
                        _ => {}
                    }
                    return Some(LRESULT(0));
                }
                WM_RBUTTONUP if menu.editing_folder() => return Some(LRESULT(0)),
                WM_RBUTTONUP if menu.is_start() => {
                    let (x,y) = xy(lp);
                    menu.point(x,y);
                    if let Some(request)=d.start_context(x, y) { deferred.push(Deferred::DockContext(request)); }
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_CLOSE | WM_CANCELMODE | WM_RBUTTONUP => { d.menu = None; }
                WM_MOUSEWHEEL => {
                    menu.scroll((wp.0 >> 16) as u16 as i16);
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_KEYDOWN if matches!(wp.0, 0x25 | 0x27) => {
                    menu.step(wp.0 == 0x27);
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_MOUSEMOVE => {
                    let (x,y) = xy(lp);
                    if !menu.tracking {
                        menu.tracking = true;
                        unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 }); }
                    }
                    if menu.point(x,y) { self.request_dock_frame(); }
                    return Some(LRESULT(0));
                }
                WM_MOUSELEAVE => {
                    menu.tracking=false;
                    menu.point(-1,-1);
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_LBUTTONUP => {
                    let (x,y) = xy(lp);
                    menu.point(x,y);
                    if menu.click_outside_popup(x,y) {
                        menu.resume_start_refresh();
                        self.request_dock_frame();
                        return Some(LRESULT(0));
                    }
                }
                WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize && menu.is_start() => {
                    if !menu.dismiss_popup() && !menu.dismiss_folder() && !menu.back_from_apps() { menu.toggle(); }
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => { d.menu = None; }
                WM_KEYDOWN if wp.0 == VK_UP.0 as usize || wp.0 == VK_DOWN.0 as usize => {
                    menu.vertical_step(wp.0 == VK_DOWN.0 as usize);
                    self.request_dock_frame();
                    return Some(LRESULT(0));
                }
                WM_KEYDOWN if wp.0 == VK_RETURN.0 as usize && lp.0 & (1 << 30) == 0 => {}
                _ => return None,
            }
            if let Some(menu) = d.menu.as_mut().filter(|m| m.in_folder() && m.folder_control()) {
                if let Some(slots) = menu.folder_action() {
                    self.st.settings.dock_options.start_slots = slots;
                    self.sync_start_edits();
                }
                return Some(LRESULT(0));
            }
            let result = d.choose_menu();
            if let Some(menu) = d.menu.as_mut() {
                menu.resume_start_refresh();
            }
            if d.menu.is_none() {
                self.dock_policy_dirty = true;
                unsafe { SetTimer(d.hwnd, 3, 250, None); }
            }
            result
        } else { match msg {
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_MOUSELEAVE
                if d.hidden() => return Some(LRESULT(0)),
            WM_HOTKEY if wp.0 == 1 => {
                d.dismiss_tray();
                unsafe { if GetCapture() == hwnd { let _ = ReleaseCapture(); } }
                self.dock_tray_dirty |= d.tray_update_pending;
                self.request_frame();
                return Some(LRESULT(0));
            }
            WM_TIMER if wp.0 == 2 => {
                unsafe { let _ = KillTimer(hwnd, 2); }
                if !self.locked && !self.display_off && !self.st.power.saver {
                    d.show_preview();
                    if d.preview.is_some() { self.request_dock_frame(); }
                }
                return Some(LRESULT(0));
            }
            WM_TIMER if wp.0 == 3 => {
                unsafe { let _ = KillTimer(hwnd, 3); }
                if let Some(p) = &mut d.preview { p.cancel_dwell(); }
                d.close_preview_if_outside(!self.locked && !self.display_off && !self.st.power.saver);
                self.request_frame();
                return Some(LRESULT(0));
            }
            WM_TIMER if wp.0 == 1 => {
                unsafe { let _ = KillTimer(hwnd, 1); }
                d.shell_refresh_pending = false;
                if let Some(p) = &mut self.switcher { p.prune_closed(); }
                if !self.locked && !self.display_off && !self.st.power.saver { d.refresh(); }
                if let Some(tray) = &self.dock_tray { if tray.remove_dead() { self.dock_tray_dirty = true; } }
                self.dock_policy_dirty = true;
                self.request_frame();
                return Some(LRESULT(0));
            }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                let (x, y) = xy(lp);
                if !d.tracking {
                    d.tracking = true;
                    unsafe {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                if d.reveal() {
                    // A one-shot guard for a leave swallowed during the surface resize.
                    unsafe { SetTimer(hwnd, 3, 400, None); }
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                let at = d.item_at(x, y);
                if let Some(p) = &mut d.preview {
                    if at != d.hover && d.menu.is_none() && d.pressed.is_none() {
                        // Preserve the diagonal grace period without extending
                        // it on every mouse move within the same neighbour.
                        if p.start_dwell(at) {
                            unsafe { SetTimer(hwnd, 3, if at.is_some() { 350 } else { 600 }, None); }
                        }
                        return Some(LRESULT(0));
                    }
                    p.cancel_dwell();
                }
                unsafe { let _ = KillTimer(hwnd, 3); }
                if d.menu.is_some() { return Some(LRESULT(0)); }
                if d.pressed.is_some() {
                    d.drag(x, y);
                    if d.moving() { self.request_dock_frame(); }
                    return Some(LRESULT(0));
                }
                let changed = at != d.hover;
                if changed {
                    d.preview = None;
                    // Hover dwell opens live previews only when intentionally watched.
                    unsafe { let _ = KillTimer(hwnd, 2); if at.is_some() { SetTimer(hwnd, 2, 450, None); } }
                }
                // Continuous pointer coordinates drive the lens. Queue at most one
                // render per vblank, even with high-polling-rate mice.
                d.aim(x, y, at);
                if d.moving() {
                    if self.locked || self.display_off || self.st.power.saver { d.animate_hover(false); }
                    else { self.request_dock_frame(); }
                } else if changed { d.paint(); }
                return Some(LRESULT(0));
            }
            WM_MOUSELEAVE => {
                d.tracking = false;
                unsafe { let _ = KillTimer(hwnd, 2); }
                // Give the pointer time to cross the gap to a preview or the tray grid.
                if let Some(p) = &mut d.preview { p.cancel_dwell(); }
                unsafe { SetTimer(hwnd, 3, if d.preview.is_some() { 600 } else { 105 }, None); }
                self.request_frame();
                return Some(LRESULT(0));
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy(lp);
                if !d.start_at(x,y) { d.menu = None; }
                d.begin_press(x, y);
                if d.pressed.is_some() {
                    unsafe { SetCapture(hwnd); }
                    if !d.pressing_overflow() && d.moving() { self.request_dock_frame(); }
                }
                return Some(LRESULT(0));
            }
            WM_LBUTTONUP => {
                let (x, y) = xy(lp);
                // The callback can synchronously replace the tray image (input methods).
                // Be first before posting the click, not after processing its reply.
                if !d.pressing_overflow() {
                    if let Some(tray) = &self.dock_tray { tray.ensure_first(); }
                }
                let result = d.finish_press(x, y);
                // The arrow has no shell callback. Replay a real icon update
                // deferred by capture, but don't request one on every toggle.
                if !matches!(result, dock_host::Action::ToggleTray) || d.tray_update_pending {
                    self.dock_tray_dirty = self.dock_tray.is_some();
                }
                if d.moving() || d.preview.is_some() { self.request_dock_frame(); }
                self.dock_policy_dirty = true;
                unsafe { let _ = ReleaseCapture(); }
                unsafe { SetTimer(hwnd, 3, 350, None); }
                result
            }
            WM_CAPTURECHANGED => {
                if d.pressed.is_some() {
                    d.cancel_press();
                    self.dock_tray_dirty = true;
                    self.request_frame();
                }
                return Some(LRESULT(0));
            }
            WM_MOUSEWHEEL => {
                let (x, y) = xy(lp);
                let mut point = POINT { x, y };
                unsafe { let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point); }
                d.wheel(point.x, point.y, ((wp.0 >> 16) as u16 as i16) as i32)
            }
            WM_DROPFILES => d.drop_files(windows::Win32::UI::Shell::HDROP(wp.0 as *mut _)),
            WM_RBUTTONUP => {
                if let Some(tray) = &self.dock_tray { tray.ensure_first(); }
                let (x, y) = xy(lp);
                let result = d.menu(d.item_at(x, y));
                if d.menu.as_ref().is_some_and(|m| m.is_bin()) {
                    if let Some(bin) = &mut self.dock_bin { bin.refresh(self.sink.clone()); }
                }
                result
            }
            _ => return None,
        }};
        match action {
            dock_host::Action::WindowsMenu(request)=>deferred.push(Deferred::DockContext(request)),
            dock_host::Action::RestoreStartPins => self.update_start_pins(None),
            dock_host::Action::StartFiles(files) => {
                for path in files {
                    dock_host::dock_start::StartPin::add(&mut self.st.settings.dock_options, &path);
                }
                self.sync_start_edits();
            }
            dock_host::Action::WindowsCommand(commands,cmd)=>deferred.push(Deferred::DockCommand(commands,cmd)),
            dock_host::Action::EmptyBin => dock_host::dock_bin::empty(SendHwnd::new(self.helper)),
            dock_host::Action::LoadStart => {
                self.sync_search_watch();
                dock_host::dock_start::refresh(self.sink.clone(), &self.st.settings.dock_options);
                self.request_dock_frame();
            }
            dock_host::Action::ToggleTray => {
                self.save_open_slots();
                if self.dock_tray_dirty { self.request_frame(); }
                self.request_dock_frame();
            }
            dock_host::Action::CheckTray => {
                self.request_dock_frame();
                if let Some(tray) = &self.dock_tray {
                    tray.ensure_first();
                    tray.adopt_missing_later();
                }
            }
            dock_host::Action::Search => self.open_dock_page(PageKind::Search),
            dock_host::Action::Control => self.open_dock_page(PageKind::Control),
            dock_host::Action::Today => self.open_dock_page(PageKind::Today),
            dock_host::Action::Settings => self.open_settings_window(Some(Section::Taskbar), deferred),
            dock_host::Action::Quit => self.quit(0),
            dock_host::Action::Disable => { self.st.settings.dock = false; self.save_settings(); self.request_frame(); }
            dock_host::Action::Pins(pins) => { self.st.settings.dock_options.pins = Some(pins); self.save_settings(); self.request_frame(); }
            dock_host::Action::TrayOrder(order, pins, slots) => {
                for dock in &mut self.dock_windows {
                    dock.sync_tray_order(&order, &pins, &slots);
                }
                self.dock_tray_dirty = true;
                self.st.settings.dock_options.tray_slots = slots;
                self.st.settings.dock_options.tray_order = order;
                self.st.settings.dock_options.tray_pins = pins;
                self.save_settings();
                self.request_frame();
            }
            dock_host::Action::StatusOrder(order) => { self.st.settings.dock_options.status_order = order; self.save_settings(); self.request_frame(); }
            dock_host::Action::VolumeWheel(delta) => {
                services::control::start(self.sink.clone());
                services::control::send(services::control::Cmd::SetVolume((self.st.volume.level + delta as f32 * 0.04).clamp(0.0, 1.0)));
            }
            dock_host::Action::None => self.request_frame(),
        }
        Some(LRESULT(0))
    }

    fn open_dock_page(&mut self, page: PageKind) {
        self.st.now = clock::mono();
        self.expand();
        self.st.page = page;
        if page == PageKind::Control {
            services::control::start(self.sink.clone());
            services::control::send(services::control::Cmd::Refresh);
        }
        if page == PageKind::Search {
            self.st.ui.search_focus = true;
            self.focus_text();
        }
        self.request_frame();
    }

    // Only write on first expansion or a change in the set of icons.
    fn save_open_slots(&mut self) {
        let options = &mut self.st.settings.dock_options;
        let Some(slots) = self.dock_windows.iter().filter_map(|d| d.open_slots())
            .find(|s| *s != options.tray_slots) else { return };
        options.tray_slots = slots.to_vec();
        for dock in &mut self.dock_windows {
            dock.sync_tray_order(&options.tray_order, &options.tray_pins, &options.tray_slots);
        }
        self.save_settings();
    }

    /// Only create the dock when enabled. Recreate on display or settings
    /// changes; its shell event registration is removed with the window.
    fn sync_dock(&mut self) {
        if !self.st.settings.dock {
            self.dock_tried = false;
            self.dock_windows.clear();
            self.dock_bin = None;
            self.dock_pins = None;
            self.dock_tray = None;
            self.dock_guard = None;
            self.sync_dock_net();
            return;
        }
        let watch_pins = self.st.settings.dock_options.sync_windows_pins && !self.locked && !self.display_off && !self.st.power.saver && self.selftest.is_none();
        if watch_pins && self.dock_pins.is_none() {
            self.dock_pins = crate::dock_pins::Watcher::start(self.sink.clone());
            self.dock_pins_dirty = true;
        } else if !watch_pins { self.dock_pins = None; }
        if self.dock_pins_dirty && watch_pins {
            self.dock_pins_dirty = false;
            let options = &mut self.st.settings.dock_options;
            if let Some(windows) = crate::dock_pins::import() {
                let pins = match (&options.pins, &options.windows_pins) {
                    (Some(pins), Some(seen)) => crate::dock_pins::merge(pins, &windows, seen),
                    (Some(pins), None) => pins.clone(),
                    (None, _) => windows.clone(),
                };
                if options.pins.as_ref() != Some(&pins) || options.windows_pins.as_ref() != Some(&windows) {
                    options.pins = Some(pins);
                    options.windows_pins = Some(windows);
                    self.save_settings();
                }
            }
        }
        if self.dock_windows.is_empty() {
            let opts = &mut self.st.settings.dock_options;
            for list in [&mut opts.tray_order, &mut opts.tray_pins] {
                let mut seen = std::collections::HashSet::new();
                list.retain_mut(|key| {
                    *key = crate::dock_tray::stable_key(std::mem::take(key));
                    seen.insert(key.clone())
                });
            }
        }
        let options = &self.st.settings.dock_options;
        if !options.replace_windows && self.dock_guard.is_some() {
            self.dock_tray = None;
            self.dock_guard = None;
            self.dock_tried = false;
        }
        if options.tray == poni_core::settings::DockTray::None { self.dock_tray = None; }
        if self.dock_windows.iter().any(|d| !d.matches(options)) {
            self.dock_tried = false;
        }
        if !self.dock_tried {
            self.dock_tried = true;
            if options.start && !self.in_selftest && !self.locked && !self.display_off {
                if !dock_host::dock_start::has_snapshot() {
                    services::search::connect(self.sink.clone());
                    dock_host::dock_start::refresh(self.sink.clone(), options);
                } else {
                    services::search::start(self.sink.clone());
                }
            }
            self.dock_windows.clear();
            for monitor in dock_host::monitors(options.monitors, self.monitor) {
                match dock_host::DockWindow::new(monitor, self.dock_guard.is_some(), options) {
                    Ok(d) => self.dock_windows.push(d),
                    Err(e) => pwarn!("dock: not made ({e})"),
                }
            }
            if self.dock_windows.is_empty() && self.dock_guard.is_some() {
                // If the replacement cannot be drawn (e.g. a display or DPI
                // change), give Explorer back immediately.
                self.dock_keys = None;
                self.dock_tray = None;
                self.dock_guard = None;
                self.st.settings.dock_options.replace_windows = false;
                self.save_settings();
                return;
            }
            self.dock_policy_dirty = true;
            self.dock_tray_dirty = self.dock_tray.is_some();
            for dock in &mut self.dock_windows {
                dock.update_badges(&self.dock_badge_counts);
                if let Some(bin)=&self.dock_bin { dock.update_bin(bin); }
            }
        }
        if self.dock_windows.is_empty() || self.locked || self.display_off || self.st.power.saver || self.selftest.is_some() {
            self.dock_bin=None;
        } else if self.dock_bin.is_none() {
            let mut bin=dock_host::dock_bin::Bin::new(self.helper);
            bin.refresh(self.sink.clone());
            self.dock_bin=Some(bin);
        }
        if !self.dock_windows.is_empty() && self.dock_guard.is_none() && options.replace_windows && self.selftest.is_none() {
            match crate::dock_taskbar::Guard::start() {
                Ok(guard) => {
                    self.dock_guard = Some(guard);
                    self.dock_tried = false;
                    self.request_frame();
                }
                Err(e) => {
                    pwarn!("dock: could not replace Windows taskbar ({e})");
                    self.st.settings.dock_options.replace_windows = false;
                    self.save_settings();
                }
            }
        }
        if self.dock_guard.is_some() && self.dock_tray.is_none() && self.st.settings.dock_options.tray != poni_core::settings::DockTray::None {
            match crate::dock_tray::host::TrayHost::start(self.sink.clone()) {
                Ok(tray) => {
                    tray.adopt_missing_later();
                    self.dock_tray = Some(tray);
                    self.dock_tray_dirty = true;
                    // Ask running desktop apps to re-register their tray icons.
                    let msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
                    unsafe { let _ = PostMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0)); }
                }
                Err(e) => {
                    pwarn!("dock tray: {e}");
                    self.st.settings.dock_options.tray = poni_core::settings::DockTray::None;
                    self.save_settings();
                }
            }
        }
        if self.dock_tray_dirty && !self.locked && !self.display_off && !self.st.power.saver {
            self.dock_tray_dirty = false;
            if let Some(tray) = &self.dock_tray {
                let icons = tray.snapshot();
                for d in &mut self.dock_windows { d.update_tray(&icons); }
                tray.set_rects(self.dock_windows.iter().flat_map(|d| d.tray_rects()).collect());
                self.save_open_slots();
            }
        }
        let playing = !self.reduce_motion && !self.locked && !self.display_off && !self.st.saving_effects() && self.st.media.as_ref().is_some_and(|m| m.is_playing());
        let dock_light = if self.st.settings.theme == Theme::Diorama {
            pill::look(&self.st, false).light
        } else {
            self.glass.app_light
        };
        for d in &mut self.dock_windows {
            d.update_status(self.st.volume, self.st.power);
            d.update_theme(self.st.accent, self.st.settings.theme, dock_light);
            d.update_cat(self.st.game.active, playing, activities::night(&self.st));
        }
        let environment = (self.locked, self.display_off, self.fullscreen_on, self.st.power.saver);
        // Keep the game's taskbar hidden while our own switcher has focus.
        if (self.switcher.is_none() || self.locked || self.display_off)
            && (environment != self.dock_environment || self.dock_policy_dirty) {
            let was_away = self.dock_environment.0 || self.dock_environment.1 || self.dock_environment.3;
            let away = self.locked || self.display_off;
            self.dock_environment = environment;
            self.dock_policy_dirty = false;
            for d in &mut self.dock_windows {
                if was_away && !away && !self.st.power.saver { d.refresh(); }
                d.update_policy(away, d.monitor().handle == self.monitor.handle && self.fullscreen_on);
            }
        }
        self.sync_dock_net();
    }

    fn sync_shortcuts(&mut self) {
        let opts = &self.st.settings.dock_options;
        let clips = opts.win_v && !self.st.tab_hidden(PageKind::Clipboard);
        let switch = opts.alt_tab;
        if self.locked || self.display_off || !switch { self.switcher = None; }
        let digits = self.dock_guard.is_some() && self.st.settings.dock_options.number_keys;
        let start = self.dock_windows.iter().any(|d| d.can_start());
        if (start || digits || clips || switch) && !self.locked && !self.display_off && self.selftest.is_none() {
            if self.dock_keys.is_none() && !self.dock_keys_failed {
                match crate::dock_keys::NumberKeys::start(self.helper) {
                    Ok(keys) => self.dock_keys = Some(keys),
                    Err(e) => {
                        self.dock_keys_failed = true;
                        pwarn!("dock keyboard hook: {e}");
                    }
                }
            }
            if let Some(keys) = &self.dock_keys { keys.configure(start, digits, clips, switch); }
        } else {
            self.dock_keys = None;
            self.dock_keys_failed = false;
        }
    }

    fn sync_dock_net(&mut self) {
        let on = !self.locked && !self.display_off && !self.st.power.saver && self.dock_windows.iter().any(|d| d.visible_for_net());
        if on == self.dock_net { return; }
        self.dock_net = on;
        self.dock_net_last = None;
        unsafe {
            // A second between samples gives the visible speed in bytes/sec.
            // No counter reads when the dial is off, hidden, or on battery saver.
            if on { SetTimer(self.hwnd, TIMER_DOCK_NET, 1000, None); }
            else { let _ = KillTimer(self.hwnd, TIMER_DOCK_NET); }
        }
    }

    fn sample_dock_net(&mut self) {
        if !self.dock_net { return; }
        let now = clock::mono();
        let Some((rx, tx)) = services::sysmon::dock_net_totals() else { self.dock_net_last = None; return; };
        if let Some((at, before_rx, before_tx)) = self.dock_net_last.replace((now, rx, tx)) {
            let total = rx.saturating_sub(before_rx).saturating_add(tx.saturating_sub(before_tx)) as f64 / (now - at).max(0.1);
            let rate = if total >= 1_000_000.0 { format!("{:.1}M/s", total / 1_000_000.0) } else { format!("{:.0}K/s", total / 1000.0) };
            for d in &mut self.dock_windows { d.update_net(&rate); }
        }
    }

    fn handle_settings_window(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, deferred: &mut Vec<Deferred>) -> Option<LRESULT> {
        let w = self.settings_win.as_mut().filter(|w| w.hwnd == hwnd)?;
        let xy = |lp: LPARAM| ((lp.0 & 0xffff) as u16 as i16 as i32, ((lp.0 >> 16) & 0xffff) as u16 as i16 as i32);
        match msg {
            WM_NCHITTEST => {
                // Empty parts of the card move the window; the shadow takes nothing.
                let (x, y) = xy(lp);
                let p = w.mouse_dip(x - w.at.0, y - w.at.1);
                let hit = if !w.card().contains(p) {
                    HTNOWHERE
                } else if w.drags_at(p) {
                    HTCAPTION
                } else {
                    HTCLIENT
                };
                Some(LRESULT(hit as isize))
            }
            // A double-click on an empty part doesn't maximize it.
            WM_NCLBUTTONDBLCLK => Some(LRESULT(0)),
            // In front again (a click on it, Alt+Tab back from the browser).
            WM_ACTIVATE if (wp.0 & 0xffff) as u32 != WA_INACTIVE => {
                self.pro_back();
                None
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy(lp);
                let p = w.mouse_dip(x, y);
                let entered = !w.tracking;
                if entered {
                    w.tracking = true;
                    unsafe {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                // Drawn again only when what's under the pointer changes.
                let hover = w.view.hover(p);
                if w.view.input.down && w.view.input.last_slider.is_some() {
                    // Coalesce high-rate mouse input. Mouse-up still paints
                    // synchronously and commits the exact release position.
                    w.view.dirty = true;
                    self.clock.set_divisor(1);
                    self.request_frame();
                    return Some(LRESULT(0));
                }
                if entered {
                    self.pro_back();
                }
                if hover {
                    self.paint_settings(deferred);
                }
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                w.tracking = false;
                w.view.leave();
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            WM_CAPTURECHANGED_ if w.view.input.down && lp.0 != hwnd.0 as isize => {
                w.view.input.cancel_press();
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy(lp);
                let p = w.mouse_dip(x, y);
                w.view.press(p);
                unsafe {
                    SetCapture(hwnd);
                }
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            WM_LBUTTONUP => {
                let (x, y) = xy(lp);
                let p = w.mouse_dip(x, y);
                w.view.release(p);
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                let raw = ((wp.0 >> 16) & 0xffff) as u16 as i16 as i32;
                let delta = raw as f32 / WHEEL_DELTA as f32;
                let (x, y) = xy(lp);
                let p = w.mouse_dip(x - w.at.0, y - w.at.1);
                // Whole notches glide; a precision touchpad's small steps follow the fingers.
                if raw % WHEEL_DELTA as i32 == 0 {
                    w.view.wheel(p, delta);
                } else {
                    w.view.scroll_by(p, delta * crate::settings_window::WHEEL_STEP);
                }
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => {
                let kind = w.view.input.mouse.map_or(CursorKind::Arrow, |p| w.view.cursor_at(p));
                unsafe {
                    let id = match kind {
                        CursorKind::Arrow => IDC_ARROW,
                        CursorKind::Hand => IDC_HAND,
                        CursorKind::Text => IDC_IBEAM,
                    };
                    if let Ok(c) = LoadCursorW(None, id) {
                        SetCursor(c);
                    }
                }
                Some(LRESULT(1))
            }
            // Windows switched between light and dark: the window follows.
            WM_SETTINGCHANGE => {
                w.refresh_mode();
                self.paint_settings(deferred);
                None
            }
            WM_CHAR if w.view.input.focused.is_some() => {
                if let Some(c) = typed_char(wp, &mut self.high_surrogate).filter(|c| !c.is_control()) {
                    w.view.input.keys.push(KeyInput::Char(c));
                    self.paint_settings(deferred);
                }
                Some(LRESULT(0))
            }
            WM_KEYDOWN => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                if wp.0 == VK_ESCAPE.0 as usize && w.view.cancel_reset() {
                    self.paint_settings(deferred);
                } else if (ctrl && wp.0 == b'W' as usize) || (wp.0 == VK_ESCAPE.0 as usize && w.view.input.focused.is_none()) {
                    self.close_settings_window();
                } else if ctrl && wp.0 == b'F' as usize {
                    w.view.focus_search();
                    self.paint_settings(deferred);
                } else if w.view.input.focused.is_some() {
                    edit_key(hwnd, wp, &mut w.view.input.keys);
                    self.paint_settings(deferred);
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.close_settings_window();
                Some(LRESULT(0))
            }
            WM_MOVE => {
                w.at = xy(lp);
                Some(LRESULT(0))
            }
            WM_DPICHANGED => {
                // Dragged onto a display with another scale: Windows' place for it, drawn at that scale.
                if let Some(r) = unsafe { (lp.0 as *const RECT).as_ref() } {
                    w.at = (r.left, r.top);
                }
                w.set_dpi((wp.0 & 0xffff) as u32);
                self.paint_settings(deferred);
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn start_visible(&self) -> bool {
        self.dock_windows.iter().any(|dock| dock.menu.as_ref().is_some_and(|menu| menu.is_start()))
    }

    fn sync_search_watch(&mut self) {
        let active = !self.locked && !self.display_off && !self.in_selftest;
        if active && (self.search_open || self.start_visible()) {
            self.app_watch.get_or_insert_with(|| SearchWatch::apps(self.hwnd));
        } else { self.app_watch = None; }
        if active && self.search_open && self.st.ui.search_input.trim().chars().nth(1).is_some() {
            self.file_watch.get_or_insert_with(|| SearchWatch::files(self.hwnd));
        } else { self.file_watch = None; }
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_CLIPS => {
                unsafe { let _ = KillTimer(self.hwnd, id); }
                if self.clipboard_open() { self.st.ui.clips.changed(); self.request_frame(); }
            }
            TIMER_APPS | TIMER_FILES => {
                unsafe { let _ = KillTimer(self.hwnd, id); }
                if self.locked || self.display_off { return; }
                if id == TIMER_FILES {
                    if self.file_watch.is_some() { services::search::files(&self.st.ui.search_input); }
                } else if self.app_watch.is_some() {
                    if self.start_visible() {
                        dock_host::dock_start::refresh(self.sink.clone(), &self.st.settings.dock_options);
                    } else if self.search_open { services::search::start(self.sink.clone()); }
                }
            }
            TIMER_HOVER => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_HOVER);
                }
                if self.st.game.active || !self.hovering || self.expanded || self.grab.is_some() {
                    self.hover_arm = None;
                } else if self.mode == Mode::Notice && self.st.notice.as_ref().is_some_and(|n| n.inline.is_some()) {
                    // A notice with an inline pill stays put under a resting
                    // pointer so the pill can be clicked (a click on the rest
                    // of the notice still opens its page). The dwell stays
                    // armed: the next movement restarts it.
                } else if self.input.mouse.and_then(|p| self.hit_at(p)).is_some_and(|h| h.id == wid(activities::PRAYER_OK_ID)) {
                    // So does the prayer countdown under a pointer resting on
                    // its OK (resting on the rest of it still opens).
                } else if self.input.mouse.and_then(|p| self.hit_at(p)).is_some_and(|h| h.id == wid(pill::diorama::BALL_ID)) {
                    // And Diorama's resting pill under a pointer resting on its
                    // glass ball, which is there to be slid.
                } else {
                    self.expand();
                }
            }
            TIMER_RAISE => {
                self.raises_left = self.raises_left.saturating_sub(1);
                if !self.locked && !self.display_off && !self.st.power.saver {
                    for dock in &self.dock_windows {
                        dock.raise_edge_if_covered();
                    }
                }
                if self.shown && !self.fullscreen_hidden {
                    self.raise_if_covered();
                } else if !self.watch_dock_edge() {
                    self.raises_left = 0;
                }
                if self.raises_left == 0 {
                    unsafe {
                        let _ = KillTimer(self.hwnd, TIMER_RAISE);
                    }
                }
                return; // Z-order alone does not change the island contents.
            }
            TIMER_COLLAPSE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_COLLAPSE);
                }
                if self.free_to_collapse() {
                    self.collapse();
                }
            }
            TIMER_WAKE => unsafe {
                self.wake_at = None;
                let _ = KillTimer(self.hwnd, TIMER_WAKE);
            },
            TIMER_SAVE => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_SAVE);
                }
                self.save_now();
            }
            TIMER_STATS if self.stats_on => {
                self.st.stats = services::sysstats::sample();
            }
            TIMER_DOCK_NET => self.sample_dock_net(),
            TIMER_MINUTE => {
                if !self.locked && !self.display_off && !self.st.power.saver {
                    if self.st.settings.check_updates && !self.st.game.active && !self.fullscreen_on && clock::mono() >= self.st.update.due {
                        self.st.update.check(&self.sink, false);
                    }
                    for d in &mut self.dock_windows { d.update_clock(); }
                }
                self.schedule_minute_timer();
                self.close_idle_phone();
            }
            TIMER_TRAY => {
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_TRAY);
                }
                self.try_add_tray();
            }
            TIMER_SELFTEST => {
                if let Some(mut t) = self.selftest.take() {
                    let done = t.step(self);
                    if let Some(code) = done {
                        unsafe {
                            let _ = KillTimer(self.hwnd, TIMER_SELFTEST);
                        }
                        self.quit(code);
                    }
                    self.selftest = Some(t);
                }
            }
            _ => {}
        }
        self.request_frame();
    }

    /// Save the Apple Music token copied from the browser (sealed with DPAPI)
    /// and take it off the clipboard.
    fn use_apple_music_token(&mut self) {
        let text = services::clipboard::read_text(self.hwnd).unwrap_or_default();
        let Some(token) = poni_core::applemusic::clean_user_token(&text) else {
            self.st.notify(Icon::Lyrics, palette::ORANGE, "No Apple Music token copied", "Copy media-user-token first", 6.0, None);
            return;
        };
        if let Err(e) = services::secret::save(&paths::apple_music_token_path(), &token) {
            pwarn!("apple music: cannot save the token ({e})");
            self.st.notify(Icon::Lyrics, palette::ORANGE, "Couldn't save the token", "Details in poni.log", 5.0, None);
            return;
        }
        pinfo!("apple music: token saved");
        services::clipboard::set_text(self.helper, "");
        if let Some(s) = self.services.as_ref() {
            s.apple_music_token_changed();
        }
        self.refetch_lyrics();
        self.st.notify(Icon::Lyrics, palette::BLUE, "Checking the Apple Music token", "One moment", 4.0, None);
    }

    fn forget_apple_music_token(&mut self) {
        if let Err(e) = services::secret::delete(&paths::apple_music_token_path()) {
            pwarn!("apple music: cannot remove the token ({e})");
            self.st.notify(Icon::Lyrics, palette::ORANGE, "Couldn't remove the token", "Details in poni.log", 5.0, None);
            return;
        }
        pinfo!("apple music: token removed");
        if let Some(s) = self.services.as_ref() {
            s.apple_music_token_changed();
        }
        self.refetch_lyrics();
        self.st.notify(Icon::Lyrics, palette::BLUE, "Apple Music lyrics off", "Lyrics from LRCLIB only", 4.0, None);
    }

    fn on_apple_music(&mut self, status: AppleMusicStatus) {
        let (color, title, subtitle) = match status {
            AppleMusicStatus::Accepted => (palette::GREEN, "Apple Music lyrics on", "LRCLIB fills in the rest"),
            AppleMusicStatus::Rejected => (palette::ORANGE, "Apple Music token not accepted", "Copy a fresh one from music.apple.com"),
            AppleMusicStatus::Unreachable => (palette::ORANGE, "Can't reach Apple Music", "Token saved; trying again later"),
            AppleMusicStatus::NoAccess => (palette::ORANGE, "No lyrics from Apple Music", "They need an Apple Music subscription"),
        };
        self.st.notify(Icon::Lyrics, color, title, subtitle, 6.0, None);
    }

    // ------------------------------------------------------------ Oyenza

    /// How the Oyenza worker should pace itself: in use (unlocked, display
    /// on) and the power source.
    fn oyenza_activity(&self) -> services::oyenza::Activity {
        let p = self.st.power;
        services::oyenza::Activity {
            in_use: !self.locked && !self.display_off,
            on_ac: p.on_ac || !p.has_battery,
            saver: p.saver,
            watching: self.oyenza_watch,
            today: self.today_watch,
            health: self.st.health_on(),
        }
    }

    /// The Oyenza page came on screen or went: the worker keeps its list live only meanwhile.
    fn set_oyenza_watch(&mut self, on: bool) {
        if on != self.oyenza_watch {
            self.oyenza_watch = on;
            self.tell_oyenza_activity();
        }
    }

    /// The Today page came on screen or went: the worker asks for the day only meanwhile.
    fn set_today_watch(&mut self, on: bool) {
        if on != self.today_watch {
            self.today_watch = on;
            self.tell_oyenza_activity();
        }
    }

    /// The Stocks page asks oyenza.trade for prices only while it is on
    /// screen and someone is at the PC (`pages::stocks::watch`); the worker
    /// starts the first time it opens.
    fn tell_oyenza_activity(&self) {
        if let Some(s) = self.services.as_ref() {
            s.oyenza_activity(self.oyenza_activity());
        }
    }

    /// Fork: the Oyenza account, money and health are removed, so no command
    /// ever reaches its service.
    fn oyenza(&self, _c: OyenzaCmd) {}

    fn on_oyenza(&mut self, ev: OyenzaEvent) {
        let now = self.st.now;
        let link_before = self.st.oyenza.link.clone();
        match ev {
            OyenzaEvent::Restored { account } => {
                self.st.oyenza.link = OyenzaLink::Connected { account };
            }
            OyenzaEvent::Connecting { code, url, expires_in_s } => {
                self.st.oyenza.link = OyenzaLink::Connecting { code, url, until: now + expires_in_s as f64 };
                // Keep the code on screen while the person goes to oyenza.app.
                if self.st.oyenza.pinned_before.is_none() {
                    self.st.oyenza.pinned_before = Some(self.st.pinned);
                }
                self.st.pinned = true;
                self.st.page = PageKind::Oyenza;
                self.expand();
            }
            OyenzaEvent::Connected { account } => {
                self.end_sign_in();
                self.st.notify(Icon::Check, palette::GREEN, "Connected to Oyenza", format!("as {account}"), 6.0, Some(NoticeAction::OpenPage(PageKind::Oyenza)));
                self.st.oyenza.link = OyenzaLink::Connected { account };
                // Signed in from the Today page: back to it, where the day comes in.
                if std::mem::take(&mut self.st.oyenza.from_today) {
                    self.st.page = PageKind::Today;
                    self.expand();
                }
            }
            OyenzaEvent::ConnectFailed(code) => {
                self.st.oyenza.from_today = false;
                self.end_sign_in();
                self.st.oyenza.link = OyenzaLink::Off;
                let (title, subtitle) = oyenza::connect_failure_text(&code);
                self.st.notify(Icon::Unlink, palette::ORANGE, title, subtitle, 6.0, None);
            }
            OyenzaEvent::ConnectCancelled => {
                self.st.oyenza.from_today = false;
                self.end_sign_in();
                self.st.oyenza.link = OyenzaLink::Off;
            }
            OyenzaEvent::Money { arrived } => {
                let o = &mut self.st.oyenza;
                o.updated_unix = Some(self.st.unix);
                let fresh = oyenza::unseen(&mut o.shown, &arrived);
                if let Some(n) = oyenza::money_notice(&fresh) {
                    let (icon, color) = match n.flow {
                        Some(oyenza::Flow::In) => (Icon::MoneyIn, palette::GREEN),
                        Some(oyenza::Flow::Out) => (Icon::MoneyOut, palette::BLUE),
                        _ => (Icon::Wallet, palette::BLUE),
                    };
                    self.oyenza_notice(icon, color, n.title, n.shown, Some(n.hidden));
                }
            }
            OyenzaEvent::Activity(a) => {
                let o = &mut self.st.oyenza;
                o.seen.note(&a.days, now);
                o.activity = Some(a);
                o.updated_unix = Some(self.st.unix);
            }
            OyenzaEvent::ActivityChecked => self.st.oyenza.updated_unix = Some(self.st.unix),
            OyenzaEvent::Bills { today, bills } => {
                let day = if today.is_empty() { self.st.day_key() } else { today };
                self.st.oyenza.bills = bills;
                self.st.oyenza.bills_today = day.clone();
                self.st.oyenza.updated_unix = Some(self.st.unix);
                self.remind_bills(&day);
            }
            OyenzaEvent::Day(day) => {
                let o = &mut self.st.oyenza;
                o.agenda = Some(day);
                o.agenda_unix = Some(self.st.unix);
                o.agenda_state = crate::state::AgendaState::Ready;
            }
            OyenzaEvent::DayUnavailable => {
                self.st.oyenza.agenda = None;
                self.st.oyenza.agenda_state = crate::state::AgendaState::Unavailable;
            }
            OyenzaEvent::DayFailed => self.st.oyenza.agenda_state = crate::state::AgendaState::Failed,
            OyenzaEvent::Pro { pro, until } => self.st.set_pro(pro, until),
            // Steps asked for before Health was switched off stay out.
            OyenzaEvent::Health(next) if self.st.health_on() => {
                if let Some(steps) = self.st.take_health(next) {
                    self.steps_notice(steps);
                }
            }
            OyenzaEvent::Health(_) => {}
            OyenzaEvent::NoteSaved(saved) => {
                let o = &mut self.st.oyenza;
                o.saving = false;
                o.input.clear();
                o.error = None;
                o.saved = Some((saved, now + oyenza::UNDO_S));
            }
            OyenzaEvent::NoteFailed { text, code } => {
                let o = &mut self.st.oyenza;
                o.saving = false;
                if o.input.trim().is_empty() {
                    o.input = text;
                }
                o.error = Some(oyenza::note_error_text(&code).into());
            }
            OyenzaEvent::Undone => self.st.oyenza.flash = Some(("Taken back".into(), now + 3.0)),
            OyenzaEvent::UndoFailed(code) => {
                let line = if code == "too_late" { "Too late to undo here. Change it in oyenza.app" } else { "Couldn't undo. Change it in oyenza.app" };
                self.st.oyenza.flash = Some((line.into(), now + 5.0));
            }
            OyenzaEvent::Disconnected { by_server } => {
                self.end_sign_in();
                self.st.oyenza = crate::state::OyenzaState::default();
                self.st.health = None;
                // Signed out: an IELTS session ends, and the ladder was the account's.
                let (title, subtitle) =
                    if by_server { ("Oyenza disconnected", "Sign in again in Settings") } else { ("Disconnected from Oyenza", "Sign in again any time in Settings") };
                self.st.notify(Icon::Unlink, palette::TEXT_DIM, title, subtitle, 6.0, None);
            }
        }
        // Signed in or out, the Oyenza page's height changes: the window fits the tallest page again.
        if self.st.oyenza.link != link_before {
            self.layout_surface();
        }
    }

    /// The pointer is back on the island, or the Settings window in front
    /// again, after the account's page was opened from here: whether a
    /// voucher used there has turned Pro on (`AppState::pro_awaited`; the
    /// service spaces the asks). Otherwise nothing is asked.
    fn pro_back(&self) {
        if self.st.pro_awaited() {
            self.oyenza(OyenzaCmd::CheckPro);
        }
    }

    /// The code is gone (signed in, refused, cancelled): the island stops
    /// staying open for it.
    fn end_sign_in(&mut self) {
        if let Some(p) = self.st.oyenza.pinned_before.take() {
            self.st.pinned = p;
            if !p {
                self.maybe_schedule_collapse();
            }
        }
    }

    /// A money or bill notice. Its sum waits for Show unless the tray's "Show
    /// amounts on the island" is on (`hidden` None: nothing to hide). While a
    /// full-screen app hides the island it waits, and shows when the island
    /// is back if it isn't old by then.
    fn oyenza_notice(&mut self, icon: Icon, color: Color, title: String, shown: String, hidden: Option<String>) {
        let now = self.st.now;
        let hide = hidden.is_some() && !self.st.settings.oyenza_show_amounts;
        let notice = Notice {
            icon,
            color,
            title,
            title_dim: String::new(),
            subtitle: if hide { hidden.unwrap_or_default() } else { shown.clone() },
            until: now + oyenza::NOTICE_S,
            action: Some(NoticeAction::OpenPage(PageKind::Oyenza)),
            inline: hide.then_some(InlineAction::ShowAmount),
            reveal: hide.then_some(shown),
        };
        if self.fullscreen_hidden {
            self.st.oyenza.held = Some((notice, now));
        } else {
            self.st.notice = Some(notice);
        }
    }

    /// The step goal notice. While a full-screen app hides the island it waits
    /// like a money notice (`AppState::show_or_hold`), and shows when the island
    /// is back if it isn't old by then.
    fn steps_notice(&mut self, steps: u32) {
        let notice = pages::health::goal_notice(steps, self.st.now + oyenza::NOTICE_S);
        self.st.show_or_hold(notice, self.fullscreen_hidden);
    }

    fn show_held_notice(&mut self, now: f64) {
        if let Some((mut n, at)) = self.st.oyenza.held.take() {
            if now - at <= oyenza::HELD_MAX_S {
                n.until = now + oyenza::NOTICE_S;
                self.st.notice = Some(n);
            }
        }
    }

    /// One reminder per bill, the day before it (or on the day, if the PC was
    /// off), from the morning on; the rest come with the next look.
    fn remind_bills(&mut self, today: &str) {
        let st = &mut self.st;
        oyenza::prune_noticed(&mut st.store.oyenza_noticed, today);
        if st.local.hour < oyenza::BILL_HOUR {
            return;
        }
        let Some(b) = oyenza::bills_to_remind(&st.oyenza.bills, today, &st.store.oyenza_noticed).first().map(|b| (*b).clone()) else { return };
        st.store.oyenza_noticed.push(oyenza::notice_key(&b));
        st.save();
        let (shown, hidden) = oyenza::bill_subtitles(&b);
        let icon = if b.is_card() { Icon::Card } else { Icon::Calendar };
        self.oyenza_notice(icon, palette::ORANGE, oyenza::bill_title(&b, today), shown, hidden);
    }

    /// Look up the current track's lyrics again (the sources changed).
    fn refetch_lyrics(&mut self) {
        if !self.st.settings.lyrics {
            return;
        }
        let Some(m) = self.st.media.clone().filter(|m| !m.title.is_empty()) else { return };
        if let Some(svc) = self.services.as_ref() {
            self.st.lyrics = LyricsState { track_key: m.track_key.clone(), status: LyricsStatus::Loading, ..Default::default() };
            svc.request_lyrics(&m);
        }
    }

    fn select_font(&mut self, stepping: bool) {
        use crate::fonts::{self, Status};
        let name = &self.st.settings.app_font;
        let optional = !fonts::pack(name).is_empty();
        crate::gfx::clear_optional_font();
        fonts::select(if optional { "Outfit" } else { name });
        // Let a quick series of arrow clicks land before requesting any files.
        self.font_due = (optional && !self.in_selftest).then(|| clock::mono() + if stepping { 0.35 } else { 0.0 });
        self.st.ui.font_status = if self.font_due.is_some() { Status::Loading } else { Status::BuiltIn };
        self.refresh_fonts();
    }

    fn refresh_fonts(&mut self) {
        if let Some(w) = &mut self.settings_win { w.view.dirty = true; }
        for dock in &mut self.dock_windows { dock.paint(); }
        self.request_frame();
    }

    /// Apply side effects of a settings change (from the menu, a reload or a page).
    fn settings_changed(&mut self, before: &Settings) {
        let prefs = &self.st.settings.notifications;
        if before.notifications.notch_only != prefs.notch_only || before.notifications.apps != prefs.apps {
            self.sync_banners(true);
        }
        if before.app_font != self.st.settings.app_font {
            self.select_font(true);
        }
        // Show over games and Hide in full-screen apps follow each other.
        self.st.settings.pair_game_stats(before);
        let now = &self.st.settings;
        if before.theme != now.theme {
            self.st.accent = theme_accent(now.theme);
        }
        if before.hide_in_fullscreen != now.hide_in_fullscreen {
            // Apply at once: show the island over the full-screen app, or hide it.
            self.on_event(AppEvent::Fullscreen(self.fullscreen_on));
        }
        if before.step_aside != self.st.settings.step_aside && self.selftest.is_none() {
            // Step aside starts or stops watching the top of the screen.
            self.sync_top_watch();
        }
        let now = &self.st.settings;
        if !before.lyrics && now.lyrics {
            if let Some(m) = self.st.media.clone() {
                let stale = self.st.lyrics.track_key != m.track_key || self.st.lyrics.status == LyricsStatus::Idle;
                if stale && !m.title.is_empty() {
                    if let Some(svc) = self.services.as_ref() {
                        self.st.lyrics = LyricsState { track_key: m.track_key.clone(), status: LyricsStatus::Loading, ..Default::default() };
                        svc.request_lyrics(&m);
                    }
                }
            }
        }
        self.st.pomodoro.cfg = self.st.settings.pomodoro.clone();
        // Notifications switched on in Settings' tabs row: listen, Windows'
        // question first; off: stop.
        let notify_was = !before.hidden_tabs.iter().any(|k| k == PageKind::Notifications.key());
        if self.st.notify_can && notify_was != self.st.notifications_on() && self.selftest.is_none() {
            if self.st.notifications_on() {
                self.start_notify(true);
            } else {
                self.stop_notify();
            }
        }
        if before.game_fps != self.st.settings.game_fps || before.game_stats != self.st.settings.game_stats || before.game_detect != self.st.settings.game_detect
            || before.auto_power_saving != self.st.settings.auto_power_saving {
            self.sync_game();
        }
        if self.st.game.reading && before.game_cpu_temp != self.st.settings.game_cpu_temp {
            if let Some(s) = &self.sysmon {
                s.game(true, self.st.settings.game_cpu_temp);
            }
        }
        // The display the island hangs on, or its width when open (the
        // Settings window has both).
        if before.monitor != self.st.settings.monitor {
            self.monitor = window::pick_monitor(self.st.settings.monitor);
            self.set_dpi(self.monitor.dpi);
            self.refresh_monitor();
        } else if before.expanded_width != self.st.settings.expanded_width
            || (before.glow == GlowStyle::Aura) != (self.st.settings.glow == GlowStyle::Aura)
        {
            self.layout_surface();
        }
        if let Some(w) = self.settings_win.as_mut() {
            w.view.dirty = true;
        }
        // System's readings at rest: its history switch, while System is on.
        let history = self.st.settings.system_history_on();
        if before.system_history_on() != history && self.selftest.is_none() {
            match &self.sysmon {
                Some(s) => s.background(history),
                None if history => self.start_sysmon(),
                None => {}
            }
            // Off while the page is closed: the kept minute goes, so the next opening starts fresh.
            if !history && !self.sysmon_on && !self.st.game.reading {
                self.st.system.clear();
            }
        }
    }

    fn on_menu(&mut self, cmd: tray::MenuCmd) {
        use tray::MenuCmd::*;
        let before = self.st.settings.clone();
        let s = &mut self.st.settings;
        match cmd {
            ToggleIdleStyle(style) => s.idle_style = style,
            SetTheme(theme) => s.theme = theme,
            ToggleSystemHistory => s.system_history = !s.system_history,
            ToggleLyrics => s.lyrics = !s.lyrics,
            TogglePronunciation => s.lyrics_pronunciation = !s.lyrics_pronunciation,
            SetHideFullscreen(hide) => s.hide_in_fullscreen = hide,
            ToggleGameStats => s.game_stats = !s.game_stats,
            ToggleSounds => s.sounds = !s.sounds,
            TogglePinned => self.st.pinned = !self.st.pinned,
            CentreIsland => s.island_x = None,
            RecordScreen => {}
            ShowSettings => self.show_settings(&mut Vec::new()),
            ToggleAutostart => {
                let on = crate::autostart::is_enabled();
                if let Err(e) = crate::autostart::set_enabled(!on) {
                    pwarn!("autostart toggle failed: {e}");
                }
                // The Settings page's switch follows.
                crate::autostart::report(self.sink.clone(), None);
            }
            OpenSettings => {
                if !paths::settings_path().exists() {
                    let _ = save_json_atomic(&paths::settings_path(), &self.st.settings);
                }
                shell::open(&paths::settings_path().to_string_lossy());
            }
            ReloadSettings => {
                // Never move the user's file aside or reset on a typo: keep the
                // current settings and say what's wrong.
                let path = paths::settings_path();
                match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| parse_json::<Settings>(&t)) {
                    Ok(s2) => {
                        let s2 = s2.sanitized();
                        let monitor_changed = s2.monitor != self.st.settings.monitor;
                        self.st.settings = s2.clone();
                        self.saved_settings = s2;
                        self.settings_writable = true;
                        if monitor_changed {
                            self.monitor = window::pick_monitor(self.st.settings.monitor);
                            self.set_dpi(self.monitor.dpi);
                        } else {
                            // The expanded width may have changed.
                            self.layout_surface();
                        }
                        self.refresh_monitor();
                    }
                    Err(e) => {
                        pwarn!("settings.json not reloaded: {e}");
                        self.st.notify(crate::icons::Icon::Sliders, palette::ORANGE, "Settings not reloaded", "settings.json has an error; see poni.log", 5.0, None);
                    }
                }
            }
            OpenDataFolder => shell::open(&paths::data_dir().to_string_lossy()),
            About => shell::open(&crate::version::notes_url()),
            LyricsCredit => shell::open("https://lrclib.net"),
            AppleMusicToken => self.use_apple_music_token(),
            AppleMusicHelp => shell::open(APPLE_MUSIC_HELP_URL),
            AppleMusicForget => self.forget_apple_music_token(),
            OyenzaSignIn => self.oyenza(OyenzaCmd::SignIn),
            OyenzaCancel => self.oyenza(OyenzaCmd::Cancel),
            OyenzaDisconnect => self.oyenza(OyenzaCmd::Disconnect),
            OyenzaOpen => shell::open(oyenza::WEB),
            // "Update to x…": the island opens on the Update sheet.
            Update => {
                self.st.open_update();
                self.expand();
            }
            CheckForUpdates => self.st.update.check(&self.sink, true),
            ToggleOyenzaAmounts => s.oyenza_show_amounts = !s.oyenza_show_amounts,
            Quit => {
                self.quit(0);
                return;
            }
        }
        self.settings_changed(&before);
        self.save_settings();
        self.request_frame();
    }

    // ------------------------------------------------------------ events

    pub fn on_event(&mut self, ev: AppEvent) {
        let now = clock::mono();
        self.st.now = now;
        if matches!(ev, AppEvent::Foreground | AppEvent::Fullscreen(_))
            && self.st.settings.dock_options.alt_tab && self.switcher.is_none() && !self.locked && !self.display_off {
            self.switch_history.foreground(unsafe { GetForegroundWindow() }, now);
        }
        let media_before = matches!(ev, AppEvent::Media(_) | AppEvent::MediaTimeline { .. }).then(|| self.media_snapshot());
        // What the Settings window shows that a service reports.
        let shown = matches!(
            ev,
            AppEvent::Autostart(_) | AppEvent::Update(_) | AppEvent::Oyenza(_) | AppEvent::Addon { .. } | AppEvent::Usage(_) | AppEvent::Located(_) | AppEvent::Notify(_)
        );
        if let Some(w) = self.settings_win.as_mut().filter(|_| shown) {
            w.view.dirty = true;
        }
        // A download's bytes coming in while nobody can see the island (locked,
        // display off) wait for the next frame something else asks for: the
        // pill catches up then, as nothing else of it moves on its own.
        let unseen = matches!(ev, AppEvent::Download { line: poni_core::ytdlp::Line::Progress { .. }, .. }) && (self.locked || self.display_off);
        match ev {
            AppEvent::Backdrop => {
                if self.glass.on_backdrop(self.hwnd, &mut self.gfx) {
                    self.request_frame();
                }
            }
            AppEvent::Media(session) => {
                let prev_key = self.st.media.as_ref().map(|m| m.track_key.clone());
                match session {
                    Some(mut s) => {
                        // Keep already-decoded art if the track didn't change.
                        if s.art.is_none() {
                            if let Some(prev) = &self.st.media {
                                if prev.track_key == s.track_key {
                                    s.art = prev.art.clone();
                                    s.art_color = prev.art_color;
                                }
                            }
                        }
                        let changed = prev_key.as_deref() != Some(s.track_key.as_str());
                        if changed {
                            self.st.lyrics = LyricsState { track_key: s.track_key.clone(), status: LyricsStatus::Idle, ..Default::default() };
                            if self.st.settings.lyrics && !s.title.is_empty() {
                                if let Some(svc) = self.services.as_ref() {
                                    self.st.lyrics.status = LyricsStatus::Loading;
                                    svc.request_lyrics(&s);
                                }
                            }
                        }
                        self.st.media = Some(s);
                    }
                    None => {
                        self.st.media = None;
                        self.st.lyrics = LyricsState::default();
                    }
                }
            }
            AppEvent::MediaTimeline { track_key, timeline } => {
                if let Some(m) = self.st.media.as_mut() {
                    if m.track_key == track_key {
                        m.timeline = timeline;
                    }
                }
            }
            AppEvent::MediaArt { track_key, art } => {
                if let Some(m) = self.st.media.as_mut() {
                    if m.track_key == track_key {
                        m.art_color = art.as_ref().map(|a| a.accent_color());
                        m.art = art;
                    }
                }
            }
            AppEvent::Lyrics { track_key, result } => {
                if self.st.lyrics.track_key == track_key {
                    match result {
                        crate::events::LyricsResult::Found { lyrics, source, ruby } => {
                            self.st.lyrics.status = LyricsStatus::Found;
                            self.st.lyrics.lyrics = Some(lyrics);
                            self.st.lyrics.source = source;
                            self.st.lyrics.ruby = ruby;
                        }
                        crate::events::LyricsResult::Instrumental => self.st.lyrics.status = LyricsStatus::Instrumental,
                        crate::events::LyricsResult::NotFound => self.st.lyrics.status = LyricsStatus::NotFound,
                        crate::events::LyricsResult::Error(e) => self.st.lyrics.status = LyricsStatus::Error(e),
                    }
                }
            }
            AppEvent::Volume { level, muted } => {
                let first = !self.st.volume.known;
                self.st.volume = crate::state::VolumeState { level, muted, known: true };
                if !first && self.st.settings.hud_volume {
                    self.st.show_hud(HudKind::Volume { level, muted }, 1.6);
                }
            }
            AppEvent::Power(p) => {
                let old = self.st.power;
                self.st.power = p;
                if self.st.settings.hud_power && p.has_battery {
                    if p.on_ac != old.on_ac {
                        self.st.show_hud(HudKind::Charging { percent: p.percent, plugged: p.on_ac }, 2.2);
                    } else if !p.on_ac && ((old.percent > 20 && p.percent <= 20) || (old.percent > 10 && p.percent <= 10)) {
                        self.st.show_hud(HudKind::LowBattery { percent: p.percent }, 4.0);
                    }
                }
            }
            AppEvent::Bluetooth { name, connected, battery, audio } => {
                if self.st.settings.hud_bluetooth {
                    self.st.show_hud(HudKind::Bluetooth { name, connected, battery, audio }, 2.6);
                }
            }
            AppEvent::Fullscreen(on) => {
                self.dock_policy_dirty = true;
                self.fullscreen_on = on;
                self.sync_game();
            }
            AppEvent::RadioWatch(watch) => {
                if self.control_open { self.radio_watch = Some(watch); }
            }
            AppEvent::ClipboardChanged => {
                unsafe { let _ = KillTimer(self.hwnd, TIMER_CLIPS); }
                if self.clipboard_open() { self.st.ui.clips.changed(); }
            }
            AppEvent::AudioDevicesChanged => {
                if self.expanded && self.st.page == PageKind::Control && !self.locked && !self.display_off {
                    services::control::send(services::control::Cmd::Refresh);
                }
            }
            AppEvent::ClipPinChanged(ok) => {
                self.st.ui.clips.saved(ok, self.sink.clone());
                self.request_frame();
            }
            AppEvent::ClipPaste(generation, data) => {
                if self.clipboard_open() && self.st.ui.clips.finish_paste(generation, data) {
                    self.send_clipboard_paste();
                }
                self.request_frame();
            }
            AppEvent::Clips(generation, items, status, failed) => {
                if self.clipboard_open() && self.st.ui.clips.append(generation, items, status, failed) {
                    self.request_frame();
                }
            }
            AppEvent::FontLoaded(name, data) => {
                self.font_busy = false;
                if self.st.settings.app_font == name {
                    self.font_due = None;
                    self.st.ui.font_status = if data.is_some_and(|files| self.gfx.install_font(name, &files)) {
                        crate::fonts::select(name);
                        crate::fonts::Status::Ready
                    } else {
                        crate::fonts::Status::Failed
                    };
                    self.refresh_fonts();
                } else if self.font_due.is_some() {
                    self.request_frame();
                }
            }
            AppEvent::SearchReady => {
                if self.expanded && self.st.page == PageKind::Search { self.request_frame(); }
            }
            AppEvent::AppsReady => {
                for d in &mut self.dock_windows {
                    if let Some(menu) = &mut d.menu { menu.apps_ready(); }
                }
                if self.expanded && self.st.page == PageKind::Search { self.request_frame(); } }
            AppEvent::DockPinsChanged => { self.dock_pins_dirty = true; self.request_frame(); },
            AppEvent::BinState(full) => {
                if let Some(bin)=&mut self.dock_bin {
                    if bin.update(full,self.sink.clone()) {
                        for d in &mut self.dock_windows {d.update_bin(bin);}
                    }
                }
            }
            AppEvent::DockStartReady => {
                for d in &mut self.dock_windows {
                    if let Some(menu) = d.menu.as_mut() { menu.loaded(); }
                }
            }
            AppEvent::DockTrayMissed => {
                if !self.locked && !self.display_off && !self.st.power.saver {
                    if let Some(tray) = &self.dock_tray { tray.adopt_missing_later(); }
                }
            }
            AppEvent::DockTrayChanged => { self.dock_tray_dirty = true; self.request_frame(); },
            AppEvent::Foreground => {
                self.dock_policy_dirty = true;
                self.request_frame();
                if self.st.settings.game_stats || self.st.settings.auto_power_saving {
                    self.sync_game();
                }
                self.start_raises();
            }
            AppEvent::TopWindows(places) => {
                // The self-test puts its own window under the island.
                if self.selftest.is_none() {
                    self.top_windows = places;
                    self.request_frame();
                }
            }
            AppEvent::ShelfAdd(paths) => {
                let n = self.st.store.shelf.add_paths(&paths, self.st.unix);
                for p in &paths {
                    self.st.cmds.push(Command::LoadThumb(p.clone()));
                }
                self.st.save();
                self.st.page = PageKind::Shelf;
                self.drag_hover = false;
                self.st.drag_hover = false;
                self.expand();
                pinfo!("shelf: {n} new item(s)");
            }
            AppEvent::DragHover(on) => {
                self.drag_hover = on;
                self.st.drag_hover = on;
                if on {
                    // The Script page takes a text file; everything else goes to the Shelf.
                    if !(self.expanded && self.st.page == PageKind::Script) {
                        self.st.page = PageKind::Shelf;
                    }
                    self.expand();
                } else {
                    self.maybe_schedule_collapse();
                }
            }
            AppEvent::ShelfThumb { path, image } => {
                // The answer to an app icon the System page asked for (only that
                // answer touches its icons), and to the Shelf when it asked too.
                let ours = self.icon_wait.remove(&path);
                let for_shelf = !ours || self.st.shelf_thumbs.contains_key(&path);
                if ours {
                    let px = pages::system::icon_px(self.gfx.scale());
                    self.st.app_icons.insert(path.clone(), image.as_ref().map(|i| pages::system::shrink_icon(i, px)));
                }
                if for_shelf {
                    self.st.shelf_thumbs.insert(path, image);
                }
            }
            AppEvent::Stats(s) => self.st.stats = s,
            AppEvent::System(m) => {
                // A reading still on its way when the page closed is dropped.
                if self.sysmon_on || self.st.game.reading {
                    self.st.system = *m;
                }
                // Over a game the frame rate goes with each reading, once a second.
                if self.st.game.reading {
                    self.st.game.rate = self.frames.as_ref().and_then(|f| f.rate());
                    let fps = self.st.game.rate.map(|r| r.fps);
                    self.st.game.history.push(fps);
                }
            }
            AppEvent::FpsAccess(a) => {
                if self.st.game.access == FpsAccess::Asking {
                    self.blur_text();
                }
                if a != self.st.game.access {
                    pinfo!("show over games: frames {a:?}");
                }
                self.st.game.access = a;
                self.sync_game();
            }
            AppEvent::AppleMusic(status) => self.on_apple_music(status),
            AppEvent::Phone(e) => self.on_phone(e),
            AppEvent::Paired(e) => self.on_paired(e),
            AppEvent::Oyenza(ev) => self.on_oyenza(ev),
            AppEvent::Autostart(on) => self.st.ui.autostart = Some(on),
            AppEvent::Addon { .. } | AppEvent::Located(_) => {}
            AppEvent::Update(event) => {
                let auto = !self.locked && !self.display_off && !self.st.power.saver && !self.fullscreen_on && !self.st.game.active;
                if crate::updates::receive(&mut self.st, &self.sink, event, auto) {
                    self.quit(0);
                }
            }
            AppEvent::Control(c) => {
                self.st.control = c;
                self.request_frame();
            }
            AppEvent::MixerLevel { id, level, muted } => {
                if let Some(session) = self.st.control.sessions.iter_mut().find(|s| s.id == id) {
                    session.level = level;
                    session.muted = muted;
                }
            }
            AppEvent::Weather(w) => {
                self.st.weather = Some(w);
                self.request_frame();
            }
            AppEvent::Notify(ev) => self.on_notify(ev),
            AppEvent::Cities { .. } | AppEvent::Stocks(_) | AppEvent::Usage(_) | AppEvent::AdzanEnded
            | AppEvent::Download { .. } | AppEvent::DownloadEnded { .. } | AppEvent::Ielts(_)
            | AppEvent::VoiceEnded | AppEvent::Notes(_) | AppEvent::NotesStopped(_) | AppEvent::MicFailed(_) => {}
            AppEvent::Log(s) => pinfo!("{s}"),
        }
        if let Some(before) = media_before {
            self.after_media_change(before, now);
        }
        if !unseen {
            self.request_frame();
        }
    }

    /// (player, track, playing) of the current media session.
    fn media_snapshot(&self) -> Option<(String, String, bool)> {
        self.st.media.as_ref().map(|m| (m.app_id.clone(), m.track_key.clone(), m.is_playing()))
    }

    /// Track the pause grace period and the title peek after a media update.
    fn after_media_change(&mut self, before: Option<(String, String, bool)>, now: f64) {
        let Some(m) = self.st.media.as_ref() else {
            self.st.media_paused_at = None;
            return;
        };
        let playing = m.is_playing();
        let same_player = before.as_ref().is_some_and(|b| b.0 == m.app_id);
        let new_track = before.as_ref().is_none_or(|b| b.1 != m.track_key);
        if playing {
            self.st.media_paused_at = None;
        } else if !same_player {
            // A different (or first) session that isn't playing: no grace.
            self.st.media_paused_at = None;
        } else if before.as_ref().is_some_and(|b| b.2) {
            // Playing -> paused: the pill lingers for a while.
            self.st.media_paused_at = Some(now);
        }
        // A new track starting while collapsed: show its title for a moment.
        if playing && new_track && !self.expanded {
            self.st.ui.peek_until = now + 3.0;
        }
    }

    // ------------------------------------------------------------ island state

    fn expand(&mut self) {
        self.quick_hidden = false;
        if !self.expanded {
            self.expanded = true;
            self.cancel_hover();
            if self.st.page == PageKind::Oyenza {
                self.oyenza(OyenzaCmd::Refresh);
            } else if self.st.page == PageKind::Notifications {
                self.notify_cmd(NotifyCmd::Check);
            }
        }
        self.request_frame();
    }

    /// (Re)start the hover dwell from `p`.
    fn arm_hover(&mut self, p: Point) {
        if self.st.game.active { return; }
        self.hover_arm = Some(p);
        unsafe {
            SetTimer(self.hwnd, TIMER_HOVER, self.st.settings.hover_delay_ms.max(1), None);
        }
    }

    fn cancel_hover(&mut self) {
        self.hover_arm = None;
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_HOVER);
        }
    }

    fn collapse(&mut self) {
        if self.expanded {
            self.expanded = false;
            if self.text_focus {
                self.blur_text();
            }
            self.set_stats(false);
            self.set_sysmon(false);
            // Oyen arrives in his tab again at the next opening.
            self.st.ui.oyen_tab = None;
            // Sums shown in the Oyenza tab hide again, and it opens on Today next time.
            self.st.oyenza.reveal = false;
            self.st.oyenza.day = oyenza::DayPick::Today;
            self.st.oyenza.scroll = 0.0;
            // Settings closes with the island: it opens again on the page it was opened from.
            if self.st.page == PageKind::Settings {
                self.st.page = self.st.ui.before_settings.take().filter(|p| pages::tabs(&self.st).contains(p)).unwrap_or_else(|| pages::first_tab(&self.st));
            }
            if self.st.page == PageKind::Clipboard {
                // A later hover must not reveal clipboard contents or steal focus.
                self.st.ui.clips.close();
                self.st.page = Some(PageKind::from_key(&self.st.store.last_page))
                    .filter(|p| *p != PageKind::Clipboard && pages::tabs(&self.st).contains(p))
                    .unwrap_or_else(|| pages::first_tab(&self.st));
            }
            self.st.update.sheet = false;
            self.st.update.said = None;
            // A notice that arrived while expanded gets its full time now.
            let min_until = self.st.now + 4.0;
            if let Some(n) = self.st.notice.as_mut() {
                n.until = n.until.max(min_until);
            }
        }
        self.request_frame();
    }

    /// Nothing holds the open island: no pointer on it, no pin, typing,
    /// file drag, press or Phone drop.
    fn free_to_collapse(&self) -> bool {
        !self.hovering && !self.st.pinned && !self.text_focus && !self.drag_hover && !self.menu_open && self.input.pressed_id.is_none() && !self.phone_holds()
    }

    /// The right-click menu closed: the island stays open with the pointer
    /// back on it, and closes after the hold's grace without.
    fn menu_closed(&mut self) {
        if !std::mem::take(&mut self.menu_open) || !self.expanded || self.hovering {
            return;
        }
        let mut pt = POINT::default();
        let on_island = unsafe { GetCursorPos(&mut pt).is_ok() && windows::Win32::Graphics::Gdi::ScreenToClient(self.hwnd, &mut pt).as_bool() } && {
            let s = self.gfx.scale();
            self.hovering_inside(Point::new(pt.x as f32 / s, pt.y as f32 / s))
        };
        if on_island {
            // As a move onto it would: watch for the pointer leaving again.
            self.hovering = true;
            unsafe {
                let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
            }
        } else {
            self.maybe_schedule_collapse();
        }
    }

    /// The pointer left the open island: it starts closing on the next frame,
    /// or after `collapse_delay_ms` when the user set a grace.
    fn pointer_left(&mut self) {
        if !self.expanded || !self.free_to_collapse() {
            return;
        }
        match self.st.settings.collapse_delay_ms {
            0 => {
                self.collapse_due = true;
                self.request_frame();
            }
            ms => unsafe {
                SetTimer(self.hwnd, TIMER_COLLAPSE, ms, None);
            },
        }
    }

    /// A hold ended (see [`HOLD_GRACE_MS`]): close soon unless the pointer is on the island.
    fn maybe_schedule_collapse(&mut self) {
        if self.expanded && !self.hovering && !self.st.pinned && !self.text_focus && !self.drag_hover && !self.menu_open && !self.phone_holds() {
            unsafe {
                SetTimer(self.hwnd, TIMER_COLLAPSE, HOLD_GRACE_MS.max(self.st.settings.collapse_delay_ms), None);
            }
        }
    }

    fn set_stats(&mut self, on: bool) {
        let on = on && !self.locked && !self.display_off && !self.st.power.saver && !self.in_selftest;
        if on == self.stats_on {
            return;
        }
        self.stats_on = on;
        unsafe {
            if on {
                services::sysstats::reset_cpu();
                self.st.stats = services::sysstats::sample();
                // One-second CPU deltas only while the readings are visible.
                SetTimer(self.hwnd, TIMER_STATS, 1000, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_STATS);
            }
        }
    }

    /// The System page opened or closed. Open, its readings arrive each
    /// second; with the history kept the minute behind them arrives at once,
    /// else each opening starts a fresh minute.
    fn set_sysmon(&mut self, on: bool) {
        if on == self.sysmon_on {
            return;
        }
        self.sysmon_on = on;
        // The self-test shows sample readings; the real sources get their own check.
        if self.selftest.is_some() {
            return;
        }
        if on && self.sysmon.is_none() {
            self.start_sysmon();
        }
        if let Some(s) = &self.sysmon {
            s.open(on);
        }
        // The readout over a game still draws from them.
        if !on && !self.st.settings.system_history_on() && !self.st.game.reading {
            self.st.system.clear();
        }
    }

    fn start_sysmon(&mut self) {
        self.sysmon_rest = self.rest_now();
        match services::sysmon::SysMon::start(self.sink.clone(), self.st.settings.system_history_on(), self.sysmon_rest) {
            Ok(s) => self.sysmon = Some(s),
            Err(e) => pwarn!("sysmon: couldn't start ({e})"),
        }
    }

    /// Nobody at the PC (locked, or the display off) and battery saver.
    fn rest_now(&self) -> poni_core::sysmon::Rest {
        poni_core::sysmon::Rest { away: self.locked || self.display_off, saver: self.st.power.saver }
    }

    /// The System reader rests while nobody is at the PC, and its kept minute
    /// also on battery saver (`poni_core::sysmon::reads`). What it drops, the
    /// page drops too, so a minute from before never shows as the last one.
    fn tell_sysmon_rest(&mut self) {
        let rest = self.rest_now();
        if rest == self.sysmon_rest || self.selftest.is_some() {
            return;
        }
        self.sysmon_rest = rest;
        if let Some(s) = &self.sysmon {
            s.rest(rest);
        }
        self.sync_game_reading();
        if !poni_core::sysmon::reads(self.sysmon_on, self.st.game.reading, self.st.settings.system_history_on(), rest) {
            self.st.system.clear();
        }
    }

    /// Shows or hides the island for what is in front now.
    fn apply_fullscreen(&mut self, now: f64) {
        let hide = self.fullscreen_on && self.st.settings.hide_in_fullscreen;
        if hide != self.fullscreen_hidden {
            self.fullscreen_hidden = hide;
            self.sync_banners(false);
            unsafe {
                let _ = ShowWindow(self.hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            self.gfx.set_shown(!hide);
            if hide {
                if self.grab.take().is_some_and(|g| g.moved) { self.dropped_island(); }
                pill::diorama::let_go(&self.st, now);
                self.input.cancel_press();
                unsafe { if GetCapture() == self.hwnd { let _ = ReleaseCapture(); } }
                self.collapse();
                self.cancel_hover();
                unsafe {
                    let _ = KillTimer(self.hwnd, TIMER_COLLAPSE);
                }
                self.hovering = false;
                self.input.mouse = None;
            }
            let why = if self.fullscreen_on && !self.st.settings.hide_in_fullscreen && self.st.game.active { " (show over games)" } else { "" };
            pinfo!("fullscreen app {}: island {}{why}", if self.fullscreen_on { "in front" } else { "gone" }, if hide { "hidden" } else { "shown" });
            if !hide && !self.fullscreen_on {
                self.show_held_notice(now);
            }
        }
        if !hide || self.watch_dock_edge() {
            // A borderless game or a browser in F11 may have taken the
            // top of the topmost band, and an island shown again after
            // a full-screen app is not raised by showing it.
            self.start_raises();
        }
    }

    /// Follow only the focused fullscreen game, including borderless fullscreen.
    fn sync_game(&mut self) {
        use poni_core::settings::GameDetect;
        let overlay = self.st.settings.game_stats && !self.st.settings.hide_in_fullscreen;
        let in_front = if self.fullscreen_on && (overlay || self.st.settings.auto_power_saving) && self.selftest.is_none() {
            services::fullscreen::fullscreen_pid().filter(|&pid| {
                !services::sysmon::is_not_a_game(pid)
                    && (self.st.settings.game_detect == GameDetect::Any
                        || services::fullscreen::d3d_exclusive()
                        || services::sysmon::is_known_game(pid)
                        || (self.st.settings.game_detect != GameDetect::Strict
                            && (services::sysmon::windows_knows_game(pid) || services::sysmon::has_game_engine(pid))))
            })
        } else {
            None
        };
        self.st.game.detected = in_front.is_some();
        let want = overlay && self.st.game.detected;
        let pid = in_front.filter(|_| want);
        if pid != self.game_pid {
            // The FPS trace belongs to one PID, even on a game-to-game switch.
            self.frames = None;
            self.st.game.rate = None;
            self.st.game.active = want;
            self.game_pid = pid;
            self.sync_banners(false);
            if want {
                self.cancel_hover();
                self.collapse();
                if matches!(self.st.game.access, FpsAccess::Failed(_)) { self.st.game.access = FpsAccess::Unknown; }
            }
            self.st.game.app = pid.and_then(services::sysmon::app_name);
            self.st.game.history = Default::default();
            self.request_frame();
        }
        self.apply_fullscreen(clock::mono());
        self.sync_game_reading();
    }

    /// Foreground and power/session events drive sampling. Keep the layout
    /// intact while paused and resume even if the game PID hasn't changed.
    fn sync_game_reading(&mut self) {
        let on = self.st.game.should_read(self.rest_now());
        if self.st.game.reading != on {
            self.st.game.reading = on;
            if on && self.sysmon.is_none() {
                self.start_sysmon();
            }
            if let Some(s) = &self.sysmon {
                s.game(on, self.st.settings.game_cpu_temp);
            }
            if !on {
                self.frames = None;
                self.st.game.rate = None;
                if !self.sysmon_on && !self.st.settings.system_history_on() {
                    self.st.system.clear();
                }
            }
            self.request_frame();
        }
        if on {
            self.sync_game_frames();
        }
    }

    fn sync_game_frames(&mut self) {
        let Some(pid) = self.game_pid else { return };
        if !self.st.settings.game_fps {
            self.frames = None;
            self.st.game.rate = None;
            return;
        }
        if self.frames.is_none() && matches!(self.st.game.access, FpsAccess::Unknown | FpsAccess::Ready) {
            match services::frames::Frames::start(pid) {
                Ok(f) => {
                    self.frames = Some(f);
                    self.st.game.access = FpsAccess::Ready;
                }
                // Tells the one-time OK apart from a sign-out still to come
                // (once: a check that said yes isn't asked again).
                Err(services::frames::StartError::NoAccess) if self.st.game.access == FpsAccess::Ready => {
                    self.st.game.access = FpsAccess::NeedsOk;
                }
                Err(services::frames::StartError::NoAccess) => self.check_fps(),
                Err(services::frames::StartError::Failed(why)) => {
                    pwarn!("frames: couldn't start ({why})");
                    self.st.game.access = FpsAccess::Failed(why);
                }
            }
        }
    }

    /// Asks (off the UI thread) whether Windows lets Poni read frames.
    fn check_fps(&mut self) {
        if self.selftest.is_some() || matches!(self.st.game.access, FpsAccess::Checking | FpsAccess::Asking) {
            return;
        }
        self.st.game.access = FpsAccess::Checking;
        services::frames::check_async(self.sink.clone());
    }

    fn watch_dock_edge(&self) -> bool {
        !self.locked && !self.display_off && !self.st.power.saver && self.st.settings.dock
            && self.st.settings.dock_options.hide == poni_core::settings::DockHide::Maximized
    }

    /// Puts the island back on top after another window came forward. Apps
    /// often make themselves topmost just after they take the focus, with no
    /// event of their own, so a few more checks follow over the next two
    /// seconds. (Exclusive full-screen still covers every window.)
    fn start_raises(&mut self) {
        if self.shown && !self.fullscreen_hidden {
            self.raise_if_covered();
        } else if !self.watch_dock_edge() {
            return;
        }
        self.raises_left = RAISE_REPEATS;
        unsafe {
            SetTimer(self.hwnd, TIMER_RAISE, RAISE_INTERVAL_MS, None);
        }
    }

    /// Raises the island when a window sits above it or it lost its topmost
    /// style, and logs each culprit once.
    fn raise_if_covered(&mut self) {
        let topmost = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) } & WS_EX_TOPMOST.0 as isize != 0;
        let above = services::fullscreen::window_above(self.hwnd);
        if topmost && above.is_none() {
            return;
        }
        let key = if topmost { above.clone().unwrap_or_default() } else { String::new() };
        if self.covered_by.insert(key) {
            match (&above, topmost) {
                (_, false) => pinfo!("island lost its topmost style; raised again"),
                (Some(class), true) => pinfo!("island covered by a {class} window; raised again"),
                (None, true) => {}
            }
        }
        self.raise_topmost();
    }

    /// Top of the topmost band, without taking the focus.
    fn raise_topmost(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn set_noactivate(&self, on: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let flag = WS_EX_NOACTIVATE.0 as isize;
            let new = if on { ex | flag } else { ex & !flag };
            if new != ex {
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new);
            }
        }
    }

    fn focus_text(&mut self) {
        if self.text_focus {
            return;
        }
        self.text_focus = true;
        unsafe {
            self.prev_foreground = GetForegroundWindow();
            self.set_noactivate(false);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(self.hwnd);
        }
    }

    fn blur_text(&mut self) {
        self.input.focused = None;
        if !self.text_focus {
            return;
        }
        self.text_focus = false;
        self.set_noactivate(true);
        unsafe {
            if !self.prev_foreground.is_invalid() && IsWindow(self.prev_foreground).as_bool() && GetForegroundWindow() == self.hwnd {
                let _ = SetForegroundWindow(self.prev_foreground);
            }
        }
        self.maybe_schedule_collapse();
    }

    fn refresh_monitor(&mut self) {
        self.dock_policy_dirty = true;
        let m = match self.st.settings.monitor {
            MonitorChoice::Cursor => {
                window::monitor_info(windows::Win32::Graphics::Gdi::HMONITOR(self.monitor.handle as *mut core::ffi::c_void))
                    .unwrap_or_else(|| window::pick_monitor(MonitorChoice::Primary))
            }
            c => window::pick_monitor(c),
        };
        if m != self.monitor {
            if self.dock_guard.is_none() || m.rect != self.monitor.rect || m.dpi != self.monitor.dpi || m.handle != self.monitor.handle { self.dock_tried = false; }
            pinfo!("monitor: {:?} dpi {}", m.rect, m.dpi);
            self.monitor = m;
            self.set_dpi(m.dpi);
            self.layout_surface();
        }
        // The refresh rate may have changed too (60 <-> 144 Hz).
        self.clock.set_monitor(m.handle);
        self.request_frame();
    }

    fn mouse_dip(&self, lp: LPARAM) -> Point {
        let x = (lp.0 & 0xffff) as u16 as i16 as f32;
        let y = ((lp.0 >> 16) & 0xffff) as u16 as i16 as f32;
        let s = self.gfx.scale();
        Point::new(x / s, y / s)
    }

    fn hit_at(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(p)).copied()
    }

    /// Whether `p` is over a part of the window that takes the mouse: the
    /// whole canvas while expanded (hit margin), only the island collapsed
    /// (floating: its outline and the gap above it, see [`hit_mask_for`]).
    fn hovering_inside(&self, p: Point) -> bool {
        if self.expanded {
            return self.island.canvas_rect_at(self.cx).contains(p);
        }
        if self.island.floating() {
            return self.hit_mask().contains(p);
        }
        self.island.body_rect_at(self.cx).contains(p)
    }

    /// Where the window takes the mouse now (see [`hit_mask_for`]).
    fn hit_mask(&self) -> HitMask {
        hit_mask_for(&self.island, self.cx, self.expanded, self.rests_hidden())
    }

    /// The closed island rests invisible, a strip at the top edge that only
    /// catches the pointer: the Hidden idle look, or stepped aside.
    fn rests_hidden(&self) -> bool {
        self.mode == Mode::Aside || (self.mode == Mode::Idle && self.st.settings.idle_style == IdleStyle::Hidden)
    }

    /// Step aside: where the island rests (what it shows at rest, the clock
    /// or the song, never the strip it steps aside to), from the edge it
    /// hangs from to its bottom, in screen pixels. Classic's shoulders and
    /// the floating Pill's gap count: they cover what is under them too.
    fn rest_rect(&self) -> RECT {
        let g = activities::geom(&activities::resting_mode(&self.st), &self.st);
        let floating = self.island.floating();
        let w = g.w + if floating { 0.0 } else { 2.0 * SHOULDER };
        let h = g.h + if floating { pill::TOP_GAP } else { 0.0 };
        let s = self.gfx.scale();
        let cx = self.surface.x as f32 + self.cx * s;
        let left = (cx - w * s / 2.0).floor() as i32;
        let right = (cx + w * s / 2.0).ceil() as i32;
        RECT { left, top: self.surface.y, right, bottom: self.surface.y + (h * s).ceil() as i32 }
    }

    /// Step aside (off since 0.2.6, see `Settings::step_aside`) while an app window
    /// reaches under where the island rests. Over a full-screen app the
    /// full-screen choice decides instead (Hide, or Stay on top for the
    /// readout over games). Each frame, before the mode is picked: it only
    /// compares a few rects.
    fn sync_aside(&mut self) {
        let r = self.rest_rect();
        let under = self.top_windows.iter().any(|t| t[0] < r.right && t[2] > r.left && t[1] < r.bottom && t[3] > r.top);
        let aside = self.st.settings.step_aside && !self.fullscreen_on && !self.st.game.active && under;
        if aside != self.st.aside {
            self.st.aside = aside;
            let why = if aside { "a window is under the island; it rests out of the way" } else { "nothing under the island; it rests as before" };
            self.log_queue.push(format!("step aside: {why}"));
        }
    }

    /// Whether `p`, where the window took the mouse, is off the island.
    /// GPU renderer: the invisible hit mask trails a moving outline by up to
    /// [`MASK_INTERVAL`], and a pointer over the part the island already left
    /// (well outside its shape and shoulders) gets no hover. Software
    /// renderer: see [`App::over_shadow`].
    fn over_stale_mask(&self, p: Point) -> bool {
        if self.input.down {
            return false;
        }
        if !self.gfx.needs_hit_mask() {
            return self.over_shadow(p);
        }
        if self.island.settled() {
            return false;
        }
        let r = if self.expanded { self.island.canvas_rect_at(self.cx) } else { self.island.hover_rect_at(self.cx).inset(-SHOULDER - 2.0, 0.0) };
        !Rect::new(r.x, r.y, r.w, r.h + 2.0).contains(p)
    }

    /// Software renderer, floating island (the Pill theme) collapsed: a
    /// layered window takes the mouse wherever its pixels aren't fully
    /// transparent. That renderer draws the pill without its shadow
    /// (`pill::shape::draw_body`), so what's left beside the outline is its
    /// anti-aliased edge: a pointer there is off the island (no hover, no
    /// click, no menu). (The GPU renderer's hit mask decides on its own.)
    /// `p` is a pixel's corner: its centre is tested, so an edge pixel the
    /// outline mostly covers still counts.
    fn over_shadow(&self, p: Point) -> bool {
        if self.expanded || !self.island.floating() || self.gfx.needs_hit_mask() {
            return false;
        }
        let half = 0.5 / self.gfx.scale();
        !self.hit_mask().contains(Point::new(p.x + half, p.y + half))
    }

    fn target_mode(&self) -> Mode {
        if self.expanded {
            return Mode::Expanded(self.st.page);
        }
        if self.quick_hidden && !self.st.game.active {
            return Mode::Aside;
        }
        activities::collapsed_mode(&self.st)
    }

    /// Island geometry for `m`. The resting pill lifts a little under the
    /// pointer: instant feedback while the hover dwell runs.
    fn geom_for(&self, m: &Mode) -> Geom {
        let g = activities::geom(m, &self.st);
        let liftable = match m {
            Mode::Idle => self.st.settings.idle_style != IdleStyle::Hidden,
            Mode::Activity(_) => true,
            _ => false,
        };
        if liftable && !self.st.game.active && self.hovering && !self.expanded {
            if pill::on(self.st.settings.theme) {
                // Floating, it swells evenly about its middle and stays a capsule.
                pill::motion::hover_lift(g)
            } else {
                Geom::new(g.w + HOVER_LIFT.0, g.h + HOVER_LIFT.1, g.r + HOVER_LIFT.2)
            }
        } else {
            g
        }
    }

    // ------------------------------------------------------------ frame

    fn refresh_time(&mut self) {
        self.st.now = clock::mono();
        self.st.local = clock::local_shown();
        self.st.unix = clock::unix_now();
    }

    fn volume_keys(&mut self, enabled: bool) {
        if self.volume_keys == enabled { return; }
        self.volume_keys = enabled;
        // Use Core Audio directly for unmodified media keys while the HUD owns them.
        for vk in 0xAD..=0xAF {
            unsafe {
                if enabled {
                    if let Err(e) = RegisterHotKey(self.helper, vk, HOT_KEY_MODIFIERS(0), vk as u32) {
                        pwarn!("Volume key {vk} unavailable: {e}");
                    }
                } else {
                    let _ = UnregisterHotKey(self.helper, vk);
                }
            }
        }
    }

    fn tick(&mut self) {
        if self.locked || self.st.now >= self.st.notification_undo_until {
            self.st.notification_undo.clear();
        }
        if !self.font_busy && !self.locked && !self.display_off && self.font_due.is_some_and(|t| self.st.now >= t) {
            self.font_due = None;
            let name = crate::fonts::choice(&self.st.settings.app_font, 0);
            self.font_busy = crate::fonts::request(name, self.sink.clone()).is_ok();
            if !self.font_busy {
                self.st.ui.font_status = crate::fonts::Status::Failed;
                if let Some(w) = &mut self.settings_win { w.view.dirty = true; }
            }
        }
        self.volume_keys(!self.in_selftest && self.st.settings.hud_volume && !self.locked && !self.display_off && !self.fullscreen_hidden);
        self.sync_dock();
        self.sync_shortcuts();
        if !self.fork_started && self.selftest.is_none() {
            self.fork_started = true;
            // SAFETY: Registers one shortcut on the helper window.
            unsafe {
                if let Err(e) = RegisterHotKey(self.helper, HOTKEY_SEARCH, MOD_ALT | MOD_NOREPEAT, 0x20) {
                    pwarn!("search: Alt+Space is taken ({e})");
                }
            }
        }
        if self.selftest.is_none() && !self.locked && !self.display_off && !self.st.power.saver && !self.fullscreen_hidden
            && !(self.st.settings.auto_power_saving && self.st.game.detected)
            && ((!self.expanded && !self.st.media.as_ref().is_some_and(|m| m.is_playing())) || (self.expanded && self.st.page == PageKind::Oyenza)) {
            services::weather::refresh_if_due(self.sink.clone());
        }
        if self.expanded && self.st.page == PageKind::Clipboard && !self.in_selftest && !self.locked && !self.display_off {
            if !self.st.ui.clips.loaded {
                self.clip_watch = Some(pages::clips::Watch::new(self.hwnd, self.sink.clone()));
                self.focus_text();
                self.st.ui.clips.load(self.sink.clone());
            } else if !self.input.down {
                self.st.ui.clips.refresh_if_needed(&self.sink);
            }
        } else {
            if self.clip_watch.take().is_some() { unsafe { let _ = KillTimer(self.hwnd, TIMER_CLIPS); } }
            self.st.ui.clips.close();
        }
        let search_open = self.expanded && self.st.page == PageKind::Search && !self.in_selftest && !self.locked && !self.display_off;
        let opening = search_open && !self.search_open;
        self.search_open = search_open;
        self.sync_search_watch();
        if opening {
            services::search::start(self.sink.clone());
            services::search::files(&self.st.ui.search_input);
        }
        let control_open = self.expanded && self.st.page == PageKind::Control && !self.in_selftest && !self.locked && !self.display_off;
        if control_open && !self.control_open {
            services::control::start(self.sink.clone());
            services::control::send(services::control::Cmd::WatchRadios);
        }
        if !control_open { self.radio_watch = None; }
        self.control_open = control_open;
        let now = self.st.now;
        if let Some(h) = &self.st.hud {
            if now >= h.until {
                self.st.hud = None;
            }
        }
        if let Some(n) = &self.st.notice {
            if !self.expanded && now >= n.until {
                self.st.notice = None;
            }
        }
        if !self.expanded && !self.locked && !self.display_off && !self.fullscreen_on && !self.st.game.active
            && self.st.notice.is_none() && self.st.hud.is_none() && !self.st.power.saver {
            crate::updates::announce(&mut self.st);
        }
        if let Some(ended) = self.st.pomodoro.tick(now) {
            pages::focus::on_phase_ended(&mut self.st, ended);
        }
        // A tab can be switched off in the separate settings window.
        if !self.in_selftest && (!PageKind::ALL.contains(&self.st.page)
            || (matches!(self.st.page, PageKind::System | PageKind::Notifications) && self.st.tab_hidden(self.st.page))) {
            self.set_page(pages::first_tab(&self.st));
        }
    }

    /// Draw and show one frame. `tick` is the vblank that triggered it (None
    /// for self-test captures, which run off the clock).
    fn frame(&mut self, deferred: &mut Vec<Deferred>, tick: Option<FrameTick>) {
        if self.fullscreen_hidden {
            // Nothing is drawn, but timers, chimes and commands keep working.
            // Glass stops copying the screen: nobody sees the island.
            let off = RECT::default();
            self.glass.sync(false, self.hwnd, &self.sink, self.monitor.handle, off, &mut self.gfx);
            self.refresh_time();
            self.tick();
            self.run_commands(deferred);
            self.paint_settings_if_dirty(deferred);
            self.clock.set_active(self.settings_moving());
            self.motion = None;
            self.schedule_wake();
            return;
        }
        self.input.still = self.reduce_motion || self.locked || self.display_off || self.st.power.saver;
        let rendered_at = clock::mono();
        self.refresh_time();
        // Stamp the frame with the vblank it will be shown after, so every
        // animation step is a whole number of refresh periods: even motion at
        // 60, 144 or 240 Hz, whatever the thread's wake-up jitter.
        let period = tick.map_or_else(|| self.clock.period(), |t| t.period);
        let anim_t = tick.map_or(rendered_at, |t| t.vblank + t.period).max(self.last_frame_t);
        let resumed = tick.is_some_and(|t| t.resumed) || self.last_frame_t == 0.0;
        // Coming out of rest, a motion advances one refresh, not the whole
        // time the clock was parked.
        let mut dt = if resumed { period } else { anim_t - self.last_frame_t };
        self.last_frame_t = anim_t;
        self.st.now = self.st.now.max(anim_t);
        self.tick();
        let now = self.st.now;

        // The pointer left the open island since the last frame: the close
        // starts on this frame, no timer in between.
        if std::mem::take(&mut self.collapse_due) && self.expanded && self.free_to_collapse() {
            self.collapse();
            self.left_at = clock::mono();
        }

        // A window under where the island rests: it rests out of the way.
        self.sync_aside();
        let target = self.target_mode();
        let mut retarget = false;
        if target != self.mode {
            if target == GAME_READOUT || self.mode == GAME_READOUT {
                if target == GAME_READOUT {
                    self.cancel_hover();
                    self.hovering = false;
                    self.grab = None;
                    self.dbl_press = false;
                    self.input = Input::default();
                    pill::diorama::let_go(&self.st, now);
                }
                set_game_click_through(self.hwnd, target == GAME_READOUT);
            }
            let new_content = activities::content_key(&target) != activities::content_key(&self.mode);
            // A morph turned around mid-fade (the pointer came back while the
            // island closed): the content coming back is the one still fading
            // out, and it fades back in from where it is, not from nothing.
            let back = self
                .outgoing
                .filter(|o| new_content && activities::content_key(&o.0) == activities::content_key(&target))
                .map(|(_, t0, _, from)| from * outgoing_left(now - t0));
            if new_content {
                // The leaving content fades from how visible it is now.
                self.outgoing = Some((self.mode, now, self.island.target(), self.island.content_alpha()));
            }
            if let (Mode::Expanded(a), Mode::Expanded(b)) = (self.mode, target) {
                if a != b {
                    let dir = if b.tab_index(&self.st) > a.tab_index(&self.st) { 1.0 } else { -1.0 };
                    self.page_anim = Some((a, now, dir));
                }
            }
            self.motion_name = motion_name(&self.mode, &target);
            self.island.set_target(self.geom_for(&target), now, new_content);
            if let Some(a) = back {
                self.island.resume_content(a);
            }
            self.mode = target;
            retarget = true;
        } else {
            // Size can change within a mode (a page's height, the hover lift); follow it.
            let g = self.geom_for(&self.mode);
            if g != self.island.target() {
                if self.island.settled() {
                    self.motion_name = "resize";
                }
                self.island.set_target(g, now, false);
                retarget = true;
            }
        }
        // A motion that starts on this frame moves one refresh's worth, even
        // when the previous frame was a slower ambient one.
        if retarget {
            dt = dt.min(period);
        }
        let dt = dt.clamp(0.0, 0.05) as f32;
        // Today's tiles need the readings only while they show (signed out it has the sign-in card, signed in the day).
        self.set_stats(self.mode == Mode::Expanded(PageKind::Oyenza) || (self.mode == Mode::Expanded(PageKind::Today) && pages::today::shows_tiles(&self.st)));
        self.set_sysmon(self.mode == Mode::Expanded(PageKind::System));
        self.set_oyenza_watch(self.mode == Mode::Expanded(PageKind::Oyenza));
        self.set_today_watch(self.mode == Mode::Expanded(PageKind::Today));
        // The Pill theme floats the island below the top edge.
        self.island.set_floating(pill::on(self.st.settings.theme).then_some(pill::TOP_GAP));
        self.island.step(dt, now);
        self.sync_room();
        self.ensure_room();
        self.sync_spot();
        self.place_island();
        self.note_motion(retarget, rendered_at, period, dt as f64);

        let scale = self.gfx.scale();
        let (sw, sh) = (self.surface.w, self.surface.h);
        let body = self.island.body_rect_at(self.cx);
        let canvas_r = self.island.canvas_rect_at(self.cx);
        let geom = self.island.current();
        let content_alpha = self.island.content_alpha();
        // Clear what the island covered last frame as well as this one.
        let extra = crate::island::aura_margin(self.st.settings.glow);
        let painted = canvas_r.inset(-extra, -extra);
        let canvas_px = px_rect(painted, scale, 1, sw, sh);
        let full = RECT { left: 0, top: 0, right: sw, bottom: sh };
        let dirty = px_union(self.prev_canvas_px.unwrap_or(full), canvas_px);
        self.prev_canvas_px = Some(canvas_px);
        if std::mem::take(&mut self.capture_next) {
            self.capture_rect = px_rect(painted, scale, 0, sw, sh);
            self.gfx.request_capture(self.capture_rect);
        }
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();

        // Stepping aside, the island flattens into the top edge and goes
        // invisible once there; coming back, it drops from the edge.
        let hidden_idle = self.rests_hidden() && (self.mode != Mode::Aside || self.island.settled());
        let season = crate::seasonal::Season::of(self.st.settings.theme);
        let show_season = season != crate::seasonal::Season::None && !hidden_idle
            && !self.locked && !self.display_off && !self.st.power.saver
            && !self.expanded && self.mode != GAME_READOUT && body.h <= 60.0;
        let still_decor = self.input.still || self.st.saving_effects();
        let season_live = show_season && !still_decor;
        let floating = self.island.floating();
        // Software renderer: what of the floating island's hit area isn't
        // drawn (the gap above it) is painted at 1/255 (see hit_mask_for).
        let float_hit = if floating && !self.expanded { self.hit_mask().rect } else { None };
        // Content is masked to the island silhouette only while the outline
        // or the content moves. At rest every layout fits inside the body,
        // and skipping the mask layer keeps ambient frames cheap.
        let morphing = !self.island.settled() || self.outgoing.is_some();
        let mode = self.mode;
        let transition = self.page_anim.and_then(|(from, t0, dir)| {
            let t = ((now - t0) / PAGE_SWITCH) as f32;
            (t < 1.0).then_some(pages::PageTransition { from, t, dir })
        });
        if transition.is_none() {
            self.page_anim = None;
        }
        // Pages lay out at their final size, centred on the morphing outline,
        // so the header and the page body don't slide with the edges; the
        // outline reveals them.
        let lay = match mode {
            Mode::Expanded(_) => {
                let tgt = self.island.target();
                Rect::new(body.center().x - tgt.w / 2.0, body.y, tgt.w, tgt.h)
            }
            _ => body,
        };
        let mut wheel_left = 0.0;
        let draw_from = clock::mono();
        let mut drawn_at = draw_from;
        // Glass: copy the screen under the window while the GPU draws (the
        // self-test brings its own backdrop), then draw this frame's glass
        // before the frame starts. The look follows the glass, light or dark.
        let glass_theme = self.st.settings.theme == Theme::Glass;
        let window_px = RECT { left: self.surface.x, top: self.surface.y, right: self.surface.x + sw, bottom: self.surface.y + sh };
        // Only while someone can see it: not while hidden, locked or the display
        // is off. Not over a full-screen app either: copying a game's screen
        // every frame costs the game (Glass draws smoked glass there).
        let copy_on = glass_theme
            && self.selftest.is_none()
            && !hidden_idle
            && !self.locked
            && !self.display_off
            && !self.fullscreen_on
            && !self.st.saving_effects()
            && matches!(self.gfx.renderer(), crate::gfx::Renderer::Gpu { .. });
        self.glass.sync(copy_on, self.hwnd, &self.sink, self.monitor.handle, window_px, &mut self.gfx);
        let mut glass_moving = false;
        let glass = if glass_theme && !hidden_idle {
            let small = !matches!(mode, Mode::Expanded(_));
            let (light, p, moving) = self.glass.frame(body, geom.r, SHOULDER, small, now, dt, scale, &mut self.gfx);
            glass_moving = moving;
            self.gfx.set_look(poni_core::look::glass(light));
            self.gfx.prepare_glass(&p, canvas_px);
            Some(p)
        } else {
            self.gfx.set_look(pill::look(&self.st, false));
            None
        };
        let (repaint, anim, focus, ui_live) = match self.gfx.begin(dirty) {
            Ok(mut canvas) => {
                if self.expanded && !canvas.on_gpu() {
                    // Near-invisible hit margin: a forgiving edge for the open
                    // panel. Collapsed, only the visible shape takes the mouse.
                    // (The GPU renderer keeps this in its hit mask instead.)
                    canvas.fill_rect(canvas_r, Color::black(1.0 / 255.0));
                } else if let Some(r) = float_hit.filter(|_| !canvas.on_gpu()) {
                    // The gap above the floating pill (or the Hidden style's
                    // band at the top edge) takes the mouse too.
                    canvas.fill_rect(r, Color::black(1.0 / 255.0));
                }
                let glow = !hidden_idle && self.st.settings.glow != GlowStyle::Off;
                let decor_time = if still_decor { 0.0 } else { now };
                let backlight = glow && self.st.settings.glow == GlowStyle::Aura && canvas.on_gpu();
                if backlight {
                    canvas.aura(&poni_core::aura::Aura::new(&self.st.settings, self.st.accent, body, decor_time));
                }
                if let Some(p) = glass.as_ref() {
                    canvas.glass(p, canvas_r);
                } else {
                    let island_color = if hidden_idle { Color::black(1.0 / 255.0) } else { palette::ISLAND };
                    let border = if hidden_idle { None } else { Some(canvas.look().border) };
                    if floating {
                        // Hidden floats nothing: its band takes the mouse.
                        if !hidden_idle {
                            pill::shape::draw_body(&mut canvas, body, geom.r, island_color, border);
                        }
                    } else {
                        canvas.notch(body, geom.r, SHOULDER, island_color, border);
                    }
                }

                if glow && !backlight {
                    draw_glow(&mut canvas, body, geom.r, floating, &self.st.settings, self.st.accent, decor_time);
                }
                if show_season {
                    season.fall(&mut canvas, body, geom.r, decor_time);
                }

                // Content scales about the top centre, where the island hangs
                // (floating, about the middle of the pill end of the morph).
                let pivot = if floating { pill::motion::pivot(body, self.island.target()) } else { Point::new(body.center().x, body.y) };
                if morphing {
                    canvas.clip(body);
                    if floating {
                        canvas.push_outline_mask(&pill::shape::segments(body, geom.r));
                    } else {
                        canvas.push_shape_mask(body, geom.r, SHOULDER);
                    }
                }

                // Outgoing content: laid out at its own (old) size, centred,
                // shrinking with the outline instead of being sliced, and
                // fading out on a smoothstep (it holds, then leaves). Drawn as
                // one layer, so it shrinks as a picture. Ghost input: no clicks.
                if let Some((m, t0, g, from)) = self.outgoing {
                    if now - t0 >= OUTGOING_FADE {
                        self.outgoing = None;
                    } else {
                        let old_body = Rect::new(body.center().x - g.w / 2.0, body.y, g.w, g.h);
                        let alpha = from * outgoing_left(now - t0);
                        let shrink = if floating { pill::motion::ghost_scale(geom, g, GHOST_MIN_SCALE) } else { (geom.w / g.w.max(1.0)).clamp(GHOST_MIN_SCALE, 1.0) };
                        let xf = scale_about(pivot, shrink);
                        let st = &mut self.st;
                        canvas.layered(old_body, alpha, xf, |c| {
                            let mut ghost_input = Input::default();
                            let mut ghost_hits = Vec::new();
                            let mut ghost = Ui::new(c, &mut ghost_input, &mut ghost_hits, now);
                            match m {
                                Mode::Expanded(page) => pages::draw_expanded(&mut ghost, st, old_body, page, None),
                                _ => activities::draw(&mut ghost, st, &m, old_body),
                            }
                        });
                    }
                }

                // Incoming content settles down from the bezel as it fades in,
                // as one layer, so its text doesn't re-hint every frame.
                let out = if content_alpha < 1.0 {
                    let grow = scale_about(pivot, CONTENT_SCALE_FROM + (1.0 - CONTENT_SCALE_FROM) * content_alpha);
                    let drop_by = if floating { pill::motion::CONTENT_DROP } else { CONTENT_DROP };
                    let xf = grow * Matrix3x2::translation(0.0, -drop_by * (1.0 - content_alpha));
                    let (input, st) = (&mut self.input, &mut self.st);
                    canvas.layered(union_rect(lay, body), content_alpha, xf, |c| draw_content(c, input, &mut hits, st, mode, lay, body, transition, now))
                } else {
                    draw_content(&mut canvas, &mut self.input, &mut hits, &mut self.st, mode, lay, body, transition, now)
                };
                wheel_left = self.input.wheel;
                if morphing {
                    canvas.pop_shape_mask();
                    canvas.unclip();
                }
                drop(canvas);
                if let Err(e) = self.gfx.end() {
                    pwarn!("EndDraw failed: {e}");
                }
                drawn_at = clock::mono();
                out
            }
            Err(e) => {
                pwarn!("begin frame failed: {e}");
                (false, false, None, false)
            }
        };
        self.hits = hits;

        // Unconsumed wheel over the header switches pages: one page per whole
        // notch, with a short cooldown so touchpads don't race through. Over
        // page content a wheel the page didn't use does nothing (a short list
        // must not jump pages where a long one would scroll).
        if let Mode::Expanded(p) = self.mode {
            let over_header = self.input.mouse.is_some_and(|m| m.y < body.y + pages::HEADER_H);
            if wheel_left != 0.0 && over_header {
                if now - self.wheel_t > 0.25 || wheel_left.signum() != self.wheel_acc.signum() {
                    self.wheel_acc = 0.0;
                }
                self.wheel_t = now;
                self.wheel_acc += wheel_left;
                if self.wheel_acc.abs() >= 1.0 && now - self.page_switch_t > 0.3 {
                    let next = pages::step_tab(p, &self.st, self.wheel_acc < 0.0);
                    self.st.cmds.push(Command::SetPage(next));
                    self.wheel_acc = 0.0;
                    self.page_switch_t = now;
                }
            }
        }
        self.input.end_frame();

        // Present. A renderer switch (GPU lost, or back) leaves the other
        // renderer's content in the window's bitmap: push the hit mask in
        // full, and redraw everything on the next frame too.
        let mut renderer_changed = self.gfx.take_renderer_changed();
        let (x, y) = (self.surface.x, self.surface.y);
        if let Err(e) = self.gfx.present(x, y) {
            pwarn!("present failed: {e}");
        } else if self.pending_banner.is_some() && self.mode == Mode::Notice && !hidden_idle {
            self.move_presented_banner();
        }
        renderer_changed |= self.gfx.take_renderer_changed();
        if renderer_changed {
            self.mask = None;
            self.prev_canvas_px = None;
        }
        let presented_at = clock::mono();
        if self.gfx.needs_hit_mask() {
            self.update_hit_mask(now);
        }
        if let (Some(t), true) = (tick, self.motion.is_some() && self.motions_logged < 6 && self.trace.len() < 200) {
            let ms = |a: f64, b: f64| ((b - a) * 1000.0) as f32;
            self.trace.push((t.periods, [ms(t.vblank, draw_from), ms(draw_from, drawn_at), ms(drawn_at, presented_at), ms(presented_at, clock::mono())]));
        }
        if !self.shown {
            self.shown = true;
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            self.gfx.set_shown(true);
            pinfo!("startup: island shown in {:.0} ms", clock::mono() * 1000.0);
        }

        match focus {
            Some(true) => self.focus_text(),
            Some(false) => self.blur_text(),
            None => {}
        }
        self.run_commands(deferred);
        self.paint_settings_if_dirty(deferred);

        // Decide whether to keep the frame clock running. Real motion runs
        // at the display's full refresh rate; ambient motion runs on every
        // n-th refresh (the equalizer near 60 fps, a drifting progress bar
        // near 30) and pauses while the session is locked or the display off.
        let ambient_ok = !self.locked && !self.display_off;
        let eq_live = ambient_ok && !still_decor && activities::is_live(&self.mode, &self.st);
        let glow_live = self.shown && !hidden_idle && !self.fullscreen_hidden && !still_decor
            && !matches!(self.st.settings.glow, GlowStyle::Off | GlowStyle::Steady);
        let drift_live = ambient_ok && (ui_live || glow_live);
        self.glass_moving = glass_moving;
        let moving = !self.island.settled()
            || anim
            || repaint
            || renderer_changed
            || glass_moving
            || !self.st.cmds.is_empty()
            || self.outgoing.is_some()
            || self.page_anim.is_some()
            || self.settings_moving();
        // The display mode's rate, not the measured period: a divisor that
        // flips between 1 and 2 would be the uneven cadence it exists to avoid.
        let hz = self.clock.nominal_hz();
        self.clock.set_divisor(if moving {
            1
        } else if eq_live {
            ambient_divisor(hz, 60.0)
        } else if !ui_live && (self.st.settings.glow == GlowStyle::Aura || (season_live && !glow_live)) {
            // Slow decorative motion shares one ambient cadence.
            ambient_divisor(hz, 20.0)
        } else {
            ambient_divisor(hz, 30.0)
        });
        self.clock.set_active(moving || eq_live || drift_live || season_live);
        self.schedule_wake();
        if !self.log_queue.is_empty() {
            let lines = std::mem::take(&mut self.log_queue);
            std::thread::spawn(move || lines.iter().for_each(|l| crate::plog::write("INFO", l)));
        }
    }

    /// GPU renderer: keep the window's invisible hit mask on the island.
    /// While the outline moves it follows at [`MASK_INTERVAL`]; at rest it
    /// matches exactly.
    fn update_hit_mask(&mut self, now: f64) {
        let mask = self.hit_mask();
        let due = match &self.mask {
            None => true,
            Some((m, at)) => *m != mask && (self.island.settled() || now - at >= MASK_INTERVAL),
        };
        if !due {
            return;
        }
        let prev = self.mask.map(|(m, _)| m);
        match self.gfx.push_hit_mask(self.surface.x, self.surface.y, &mask, prev.as_ref()) {
            Ok(()) => self.mask = Some((mask, now)),
            Err(e) => {
                pwarn!("hit mask update failed: {e}");
                self.mask = None;
            }
        }
    }

    /// Track how smoothly the outline moves. The first morphs after start
    /// are logged (the CI smoke test reads them); after that only morphs
    /// that dropped frames, at most one a minute.
    fn note_motion(&mut self, retarget: bool, t: f64, period: f64, dt: f64) {
        let moving = !self.island.settled();
        if retarget || !moving {
            if let Some(mut m) = self.motion.take() {
                if !moving {
                    m.frame(t);
                }
                let early = self.motions_logged < 20;
                if m.frames >= 4 && (early || (m.hitches > 0 && t - self.hitch_logged_at > 60.0)) {
                    let dwm = match (self.dwm_at_start, dwm_counters()) {
                        (Some(a), Some(b)) => format!(", dwm {} refreshes / {} composed / {} missed", b.0.wrapping_sub(a.0), b.1.wrapping_sub(a.1), b.2.wrapping_sub(a.2)),
                        _ => String::new(),
                    };
                    self.log_queue.push(format!("{} ({}{dwm})", m.summary(), self.renderer_name()));
                    if self.motions_logged < 6 && !self.trace.is_empty() {
                        let col = |i: usize| self.trace.iter().map(|f| format!("{:.1}", f.1[i])).collect::<Vec<_>>().join(" ");
                        let periods: Vec<String> = self.trace.iter().map(|f| f.0.to_string()).collect();
                        self.log_queue.push(format!("  vblanks {}; late ms {}; draw ms {}; present ms {}; mask ms {}", periods.join(" "), col(0), col(1), col(2), col(3)));
                    }
                    self.motions_logged += 1;
                    if !early {
                        self.hitch_logged_at = t;
                    }
                }
            }
        }
        if moving {
            match self.motion.as_mut() {
                Some(m) => m.frame(t),
                None => {
                    self.motion = Some(MotionStats::begin(self.motion_name, t, period, dt));
                    self.trace.clear();
                    self.dwm_at_start = dwm_counters();
                }
            }
        }
    }

    fn renderer_name(&self) -> &'static str {
        match self.gfx.renderer() {
            crate::gfx::Renderer::Gpu { warp: false } => "gpu",
            crate::gfx::Renderer::Gpu { warp: true } => "gpu-warp",
            crate::gfx::Renderer::Software => "software",
        }
    }

    /// Wake up for the next visible change (HUD expiry, countdown second, …).
    fn schedule_wake(&mut self) {
        let now = self.st.now;
        let mut next: Option<f64> = None;
        let mut consider = |t: f64| {
            if t > now {
                next = Some(next.map_or(t, |n: f64| n.min(t)));
            }
        };
        if let Some(t) = self.font_due.filter(|_| !self.font_busy && !self.locked && !self.display_off) {
            consider(t);
        }
        if let Some(h) = &self.st.hud {
            consider(h.until);
        }
        if let Some(n) = &self.st.notice {
            consider(n.until);
        }
        // While hidden for a full-screen app only the phase end matters.
        let visible = !self.fullscreen_hidden;
        if let Some(b) = self.st.pomodoro.next_second_boundary(now).filter(|_| visible) {
            consider(now + b + 0.005);
        }
        if let poni_core::pomodoro::RunState::Running { ends_at } = self.st.pomodoro.run {
            consider(ends_at + 0.005);
        }
        // The music pill wakes for every sung line (in every theme), and Pill's
        // pills for their own changes; nobody sees those while the session is
        // locked or the display is off, so they rest then (the lock and
        // display events ask for a frame, which picks them up again).
        let singing = self.mode == Mode::Activity(activities::Activity::Media);
        let watched = visible && !((pill::on(self.st.settings.theme) || singing) && (self.locked || self.display_off));
        let still_decor = self.input.still || self.st.saving_effects();
        if let Some(t) = activities::next_wake(&self.mode, &self.st, still_decor).filter(|_| watched) {
            consider(t);
        }
        if let Mode::Expanded(p) = self.mode {
            // A page's own changes rest while nobody is at the PC (the Prayer
            // page's countdown ticks every second); the lock and display
            // events ask for a frame, which picks them up again.
            let away = self.locked || self.display_off;
            if let Some(t) = pages::next_wake(p, &self.st, still_decor).filter(|_| visible && !away) {
                consider(t + 0.005);
            }
        }
        if !self.st.notification_undo.is_empty() { consider(self.st.notification_undo_until); }
        if next == self.wake_at { return; }
        if let Some(t) = next {
            let ms = (((t - now) * 1000.0).ceil() as u32).clamp(10, 3_600_000);
            self.wake_at = (unsafe { SetTimer(self.hwnd, TIMER_WAKE, ms, None) } != 0).then_some(t);
        } else {
            self.wake_at = None;
            unsafe { let _ = KillTimer(self.hwnd, TIMER_WAKE); }
        }
    }

    fn schedule_minute_timer(&mut self) {
        let t = clock::local_now();
        let ms = (60 - t.second as u32).max(1) * 1000 + 20;
        unsafe {
            SetTimer(self.hwnd, TIMER_MINUTE, ms, None);
        }
    }

    /// Run a notice's inline action in place (the island stays collapsed),
    /// then show a check mark in the pill briefly before the notice leaves.
    fn run_inline_action(&mut self, a: InlineAction) {
        self.refresh_time();
        if a == InlineAction::Open {
            // Another app's notification: that app opens and the notice goes.
            if let Some(Notice { action: Some(NoticeAction::OpenNotification(id)), .. }) = self.st.notice.take() {
                self.open_notification(id);
            }
            return;
        }
        if a == InlineAction::Hide {
            // Gone at once, the way a notice leaves when its time is up.
            if let Some(n) = self.st.notice.as_mut() {
                n.until = self.st.now;
            }
            return;
        }
        if a == InlineAction::WhatsNew && self.st.notice.as_ref().is_some_and(|n| n.icon != Icon::Check) {
            shell::open(&crate::version::notes_url());
        }
        let st = &mut self.st;
        // Already done: the check mark is showing.
        if st.notice.as_ref().is_none_or(|n| n.icon == Icon::Check) {
            return;
        }
        if a == InlineAction::ShowAmount {
            // The sum and sender take the subtitle's place for a few seconds; the
            // pill turns into a check (activities.rs inline_done).
            let until = st.now + oyenza::SHOWN_S;
            if let Some(n) = st.notice.as_mut() {
                if let Some(text) = n.reveal.take() {
                    n.subtitle = text;
                    n.until = n.until.max(until);
                }
            }
            return;
        }
        match a {
            InlineAction::StartFocus => st.pomodoro.start(st.now),
            InlineAction::ShowAmount | InlineAction::StopAdzan | InlineAction::Hide | InlineAction::WhatsNew | InlineAction::Open => {}
        }
        let until = st.now + INLINE_DONE_S;
        if let Some(n) = st.notice.as_mut() {
            n.icon = Icon::Check;
            n.until = until;
        }
        pinfo!("notice: inline action {a:?} done");
    }

    fn set_page(&mut self, p: PageKind) {
        if !PageKind::ALL.contains(&p) { return; }
        if p != self.st.page {
            self.st.page = p;
            // Settings is never where the island opens next time.
            if p != PageKind::Settings {
                self.st.update.sheet = false;
                self.st.update.said = None;
                if p != PageKind::Clipboard { self.st.store.last_page = p.key().to_string(); }
                unsafe {
                    SetTimer(self.hwnd, TIMER_SAVE, 800, None);
                }
            } else {
                crate::autostart::report(self.sink.clone(), None);
            }
            self.set_stats(matches!(p, PageKind::Today | PageKind::Oyenza) && self.expanded);
            self.set_sysmon(p == PageKind::System && self.expanded);
            if self.text_focus {
                self.blur_text();
            }
            if p == PageKind::Search && !self.in_selftest {
                self.st.ui.search_focus = true;
                self.focus_text();
            } else if p == PageKind::Oyenza {
                self.oyenza(OyenzaCmd::Refresh);
            } else if p == PageKind::Notifications {
                self.notify_cmd(NotifyCmd::Check);
            }
        }
    }

    fn clipboard_open(&self) -> bool {
        !self.locked && !self.display_off && self.expanded && self.st.page == PageKind::Clipboard && self.st.ui.clips.loaded
    }

    fn send_clipboard_paste(&mut self) {
        let target = self.prev_foreground;
        self.collapse();
        if !target.is_invalid() && target != self.hwnd && unsafe { GetForegroundWindow() } == target {
            crate::dock_keys::paste();
        }
    }

    fn run_commands(&mut self, deferred: &mut Vec<Deferred>) {
        let cmds = std::mem::take(&mut self.st.cmds);
        for c in cmds {
            match c {
                Command::Media(m) => {
                    if let Some(s) = self.services.as_ref() {
                        s.media_cmd(m.clone());
                    }
                    // Optimistic UI for play/pause.
                    if m == MediaCmd::PlayPause {
                        if let Some(ms) = self.st.media.as_mut() {
                            let now = self.st.now;
                            let pos = ms.timeline.position_at(now);
                            ms.timeline.position_s = pos;
                            ms.timeline.sampled_at = now;
                            ms.timeline.playing = !ms.timeline.playing;
                            // The player's confirmation will match this, so
                            // start (or end) the pause grace period here.
                            self.st.media_paused_at = (!ms.timeline.playing).then_some(now);
                        }
                    }
                }
                Command::OpenPath(p) => shell::open(&p),
                Command::RevealPath(p) => shell::reveal(&p),
                Command::DragOut(paths) => deferred.push(Deferred::DragOut(paths)),
                Command::LoadThumb(p) => {
                    if !self.st.shelf_thumbs.contains_key(&p) {
                        self.st.shelf_thumbs.insert(p.clone(), None);
                        services::imaging::load_thumb_async(p, self.sink.clone());
                    }
                }
                Command::FocusText => self.focus_text(),
                Command::BlurText => self.blur_text(),
                Command::RecordScreen | Command::Record | Command::RecordPause | Command::RecordResume
                | Command::RecordStop | Command::ScriptPaste => {}
                Command::FontPackage => {
                    use crate::fonts::{self, Status};
                    match self.st.ui.font_status {
                        Status::Failed => self.select_font(false),
                        Status::Ready | Status::RemoveFailed => {
                            if fonts::remove(&paths::addons_dir().join("fonts"), &self.st.settings.app_font).is_ok() {
                                self.st.settings.app_font = "Outfit".into();
                                self.select_font(false);
                                self.save_settings();
                            } else {
                                self.st.ui.font_status = Status::RemoveFailed;
                                self.refresh_fonts();
                            }
                        }
                        _ => {}
                    }
                }
                Command::ExportSettings | Command::RestoreSettings => {
                    if let Some(w) = &self.settings_win {
                        deferred.push(Deferred::SettingsFile(w.hwnd, matches!(c, Command::RestoreSettings)));
                    }
                }
                Command::SaveSettings => {
                    let before = self.saved_settings.clone();
                    self.settings_changed(&before);
                    self.save_settings();
                }
                Command::OpenSettings => self.show_settings(deferred),
                Command::SaveStore => unsafe {
                    SetTimer(self.hwnd, TIMER_SAVE, 800, None);
                },
                Command::SetPage(p) => self.set_page(p),
                Command::OpenSystem(m) => {
                    self.st.ui.system_module = m;
                    self.set_page(PageKind::System);
                }
                Command::CheckFps => self.check_fps(),
                Command::AllowFps => {
                    // The island takes the focus for Windows' prompt (a
                    // background app's prompt waits in the taskbar), as for typing.
                    self.focus_text();
                    self.st.game.access = FpsAccess::Asking;
                    services::frames::request_access(self.sink.clone(), SendHwnd::new(self.hwnd));
                }
                Command::LoadAppIcon(path) => {
                    if !self.st.app_icons.contains_key(&path) {
                        self.st.app_icons.insert(path.clone(), None);
                        self.icon_wait.insert(path.clone());
                        services::imaging::load_thumb_async(path, self.sink.clone());
                    }
                }
                Command::SetPinned(b) => {
                    self.st.pinned = b;
                    if !b {
                        self.maybe_schedule_collapse();
                    }
                }
                Command::ToggleClipPin(index) => {
                    if self.clipboard_open() {
                        self.st.ui.clips.toggle(index, self.sink.clone());
                    }
                    self.request_frame();
                }
                Command::PasteHistory(index) => {
                    if self.clipboard_open() && self.st.ui.clips.paste(index, self.sink.clone()) {
                        self.send_clipboard_paste();
                    }
                    self.request_frame();
                }
                Command::HideIsland => {
                    self.cancel_hover();
                    self.hovering = false;
                    self.input.mouse = None;
                    self.collapse_due = false;
                    self.left_at = f64::NEG_INFINITY;
                    self.quick_hidden = true;
                    self.collapse();
                }
                Command::Collapse => self.collapse(),
                Command::Play(s) => services::sound::play(s),
                Command::OpenUrl(u) => shell::open(&u),
                Command::OpenAccount => {
                    shell::open(poni_core::oyenza::ACCOUNT_PAGE);
                    self.st.await_pro();
                    self.oyenza(OyenzaCmd::AccountOpened);
                }
                Command::CheckForUpdates => self.st.update.check(&self.sink, false),
                Command::Update => {
                    if self.st.update.phase == crate::updates::Phase::Ready {
                        self.save_settings();
                        self.save_now();
                    }
                    self.st.update.apply(&self.sink);
                }
                Command::WantStats(b) => self.set_stats(b),
                Command::SetAutostart(on) => {
                    self.st.ui.autostart = Some(on);
                    crate::autostart::report(self.sink.clone(), Some(on));
                }
                Command::Phone(c) => self.phone_cmd(c),
                Command::Pair(c) => self.pair_cmd(c),
                Command::Oyenza(c) => self.oyenza(c),
                Command::Usage(_) | Command::Ielts(_) | Command::Notes(_) | Command::GetCities(_) | Command::Download(_) => {}
                Command::Notify(c) => self.notify_cmd(c),
            }
        }
        self.sync_phone_offer();
        self.sync_pair_offer();
    }

    // ------------------------------------------------------------ notifications

    /// Notifications came on (`ask`: by its chip in Settings' tabs row, so
    /// Windows' question comes now) or the app started with it on.
    fn start_notify(&mut self, ask: bool) {
        self.st.notify_access = NotifyAccess::Unknown;
        if self.notify.is_none() {
            self.notify = services::notifications::Listener::start(self.sink.clone(), ask);
        }
    }

    /// Off: stop listening (dropping the listener stops it).
    fn stop_notify(&mut self) {
        self.notify = None;
        self.sync_banners(false);
        self.pending_banner = None;
        self.st.recent_notifications.clear();
        self.st.notification_undo.clear();
        self.dock_badges.clear();
        self.dock_badges_waiting = false;
        self.dock_badges_touched.clear();
        self.update_dock_badges();
        self.st.notify_access = NotifyAccess::Unknown;
    }

    fn sync_banners(&mut self, refresh: bool) {
        let available = self.st.notify_access == NotifyAccess::Allowed
            && self.notify.as_ref().is_some_and(|listener| listener.listening())
            && self.st.notifications_on() && !self.locked && !self.display_off
            && !self.fullscreen_hidden && self.game_pid.is_none();
        self.banner_policy.sync(&self.st.settings.notifications, available, refresh);
        if !available || !self.st.settings.notifications.notch_only { self.pending_banner = None; }
    }

    fn move_presented_banner(&mut self) {
        let Some((id, created)) = self.pending_banner.take() else { return };
        if self.locked || self.display_off || self.game_pid.is_some() || self.fullscreen_hidden
            || self.st.notify_access != NotifyAccess::Allowed
            || !matches!(self.st.notice.as_ref().and_then(|n| n.action.as_ref()),
                Some(NoticeAction::OpenNotification(key)) if *key == id) { return; }
        if let Some((_, seen, _)) = self.st.recent_notifications.iter()
            .find(|(key, row, _)| *key == id && row.created == created) {
            services::notifications::banner::move_to_history(id, seen.clone());
        }
    }

    fn open_notification(&self, id: u32) {
        if let Some((_, seen, _)) = self.st.recent_notifications.iter().find(|entry| entry.0 == id) {
            services::notifications::open(seen.clone(), self.sink.clone());
        }
    }

    fn forget_notice(&mut self, id: u32) {
        if self.pending_banner.is_some_and(|(key, _)| key == id) { self.pending_banner = None; }
        let matches = |n: &Notice| matches!(n.action, Some(NoticeAction::OpenNotification(key)) if key == id);
        if self.st.notice.as_ref().is_some_and(matches) { self.st.notice = None; }
        if self.st.oyenza.held.as_ref().is_some_and(|(n, _)| matches(n)) { self.st.oyenza.held = None; }
    }

    fn notify_cmd(&mut self, c: NotifyCmd) {
        match c {
            NotifyCmd::Ask => {
                if let Some(l) = self.notify.as_mut() {
                    l.ask();
                }
            }
            NotifyCmd::Check => {
                if let Some(l) = self.notify.as_mut() {
                    l.check();
                }
            }
            NotifyCmd::OpenWindowsSettings => shell::open_notification_settings(),
            NotifyCmd::Open(id) => {
                self.collapse();
                self.open_notification(id);
            }
            NotifyCmd::Clear => {
                self.st.clear_recent();
                for i in 0..self.st.notification_undo.len() {
                    let id = self.st.notification_undo[i].0;
                    if self.dock_badges_waiting { self.dock_badges_touched.insert(id); }
                    self.dock_badges.remove(&id);
                    self.forget_notice(id);
                }
                self.update_dock_badges();
                self.save_settings();
                self.request_frame();
            }
            NotifyCmd::UndoClear => {
                for (id, app_id, name) in self.st.undo_clear() {
                    self.dock_badges.insert(id, (app_id, name));
                }
                self.update_dock_badges();
                self.save_settings();
                self.request_frame();
            }
        }
    }

    fn on_notify(&mut self, ev: NotifyEvent) {
        if !self.st.notifications_on() {
            return;
        }
        match ev {
            NotifyEvent::OpenFailed => {
                self.st.notify(crate::icons::Icon::Bell, palette::ORANGE, "Couldn't open notification",
                    "Open the sending app to view it.", 4.0, None);
            }
            NotifyEvent::Access(a) => {
                if a == NotifyAccess::Allowed && self.st.notify_access != NotifyAccess::Allowed {
                    self.dock_badges_waiting = true;
                    self.dock_badges_touched.clear();
                } else if a != NotifyAccess::Allowed && a != NotifyAccess::Asking {
                    self.pending_banner = None;
                    self.st.recent_notifications.clear();
                    self.st.notification_undo.clear();
                    self.dock_badges.clear();
                    self.dock_badges_waiting = false;
                    self.dock_badges_touched.clear();
                    self.update_dock_badges();
                }
                self.st.notify_access = a;
                if let Some(l) = self.notify.as_mut() {
                    l.follow(a);
                }
                self.sync_banners(false);
            }
            NotifyEvent::BadgeSnapshot(notes) => {
                if self.dock_badges_waiting {
                    for (id, app_id, name) in notes {
                        if !self.dock_badges_touched.contains(&id) { self.dock_badges.insert(id, (app_id, name)); }
                    }
                    self.dock_badges_waiting = false;
                    self.dock_badges_touched.clear();
                    self.update_dock_badges();
                }
            }
            NotifyEvent::Badge { id, app } => {
                if self.dock_badges_waiting { self.dock_badges_touched.insert(id); }
                if let Some(app) = app { self.dock_badges.insert(id, app); }
                else {
                    self.dock_badges.remove(&id);
                    self.st.notification_undo.retain(|entry| entry.0 != id);
                    self.st.recent_notifications.retain(|entry| entry.0 != id);
                    self.forget_notice(id);
                }
                self.update_dock_badges();
            }
            NotifyEvent::Apps(apps) => {
                let mut changed = false;
                for (id, name) in apps {
                    changed |= self.st.settings.notifications.remember(&id, &name).1;
                }
                if changed {
                    self.st.cmd(Command::SaveSettings);
                }
            }
            NotifyEvent::Recent(entries) => {
                if !self.dock_badges_waiting { return; }
                let cleared = &mut self.st.settings.notifications.cleared;
                let previous = cleared.len();
                cleared.retain(|key| entries.iter().any(|(id, seen, _)| (*id, seen.created) == *key));
                if cleared.len() != previous { self.st.cmd(Command::SaveSettings); }
                for (id, seen, image) in entries {
                    if self.dock_badges_touched.contains(&id) { continue; }
                    if self.st.settings.notifications.cleared.contains(&(id, seen.created)) {
                        self.dock_badges_touched.insert(id);
                    } else {
                        self.st.recent_notifications.push((id, seen, image));
                    }
                }
            }
            NotifyEvent::Seen(id, seen, image) => {
                if self.st.notify_access != NotifyAccess::Allowed || !self.dock_badges.contains_key(&id) { return; }
                if self.st.settings.notifications.cleared.contains(&(id, seen.created)) {
                    self.dock_badges.remove(&id);
                    self.update_dock_badges();
                    return;
                }
                self.st.recent_notifications.retain(|entry| entry.0 != id);
                let image = image.or_else(|| crate::services::search::shortcut(&seen.app)
                    .and_then(|target| crate::dock_host::app_icon(&target)));
                self.st.notification_undo.retain(|entry| entry.0 != id);
                self.st.recent_notifications.insert(0, (id, seen.clone(), image));
                self.st.ui.notification_scroll = 0.0;
                self.st.ui.notification_motion = Default::default();
                let (shows, changed) = self.st.settings.notifications.remember(&seen.app_id, &seen.app);
                if changed {
                    self.st.cmd(Command::SaveSettings);
                }
                // Nobody would see it: Windows keeps it in its own list.
                if !shows || self.locked || self.display_off {
                    return;
                }
                // Fork: no pop-ups while a game is on; the Notifications tab
                // still has them afterwards.
                let in_game = self.game_pid.is_some();
                if let Some(n) = pages::notifications::message_notice(id, &seen, &self.st.settings.notifications, self.st.accent, self.st.now).filter(|_| !in_game) {
                    self.pending_banner = (!self.fullscreen_hidden && self.banner_policy.needs_fallback(&seen.app_id))
                        .then_some((id, seen.created));
                    self.st.show_or_hold(n, self.fullscreen_hidden);
                }
            }
        }
    }

    fn update_dock_badges(&mut self) {
        let mut counts = std::collections::HashMap::<String, u32>::new();
        for (id, name) in self.dock_badges.values() {
            let id = id.to_ascii_lowercase();
            let name = name.to_ascii_lowercase();
            *counts.entry(id.clone()).or_default() += 1;
            if name != id { *counts.entry(name).or_default() += 1; }
        }
        self.dock_badge_counts = counts;
        for dock in &mut self.dock_windows { dock.update_badges(&self.dock_badge_counts); }
    }

    // ------------------------------------------------------------ phone drop

    /// The QR code waits for a phone, or a phone waits for an answer (Shelf
    /// page only), or a reading is under way (Script page only).
    fn phone_holds(&self) -> bool {
        self.st.page_holds_island()
    }

    fn phone_cmd(&mut self, c: PhoneCmd) {
        match c {
            PhoneCmd::Open => self.open_phone(),
            PhoneCmd::Close => self.close_phone(),
            PhoneCmd::Answer { id, accept } => {
                if let Some(svc) = &self.phone {
                    svc.answer(id, accept);
                }
                let until = self.st.now + pages::shelf::PHONE_OUTCOME_S;
                if let Some(pd) = self.st.phone.as_mut() {
                    if let Some(a) = pd.ask.take_if(|a| a.id == id) {
                        if accept {
                            pd.transfer = Some(PhoneTransfer { id, from: a.from, file: 0, files: a.files.len(), done: 0, total: a.total });
                        } else {
                            pd.outcome = Some((format!("Declined {} from {}", files_label(a.files.len()), a.from), false, until));
                        }
                    }
                }
                self.maybe_schedule_collapse();
            }
        }
    }

    fn open_phone(&mut self) {
        if let Some(old) = self.phone.take() {
            old.stop();
        }
        let mut pd = PhoneDrop::default();
        if self.selftest.is_some() {
            pd.error = Some("Phone drop is off in the self-test.".into());
        } else {
            let offer = self.st.store.shelf.paths();
            match services::phonedrop::PhoneDrop::start(self.sink.clone(), offer.iter().map(PathBuf::from).collect()) {
                Ok((svc, url)) => {
                    pd.qr = QrMatrix::encode(&url);
                    pd.url = url;
                    self.phone_offer = offer;
                    self.phone = Some(svc);
                }
                Err(e) => {
                    pwarn!("phone drop: {e}");
                    pd.error = Some(e);
                }
            }
        }
        self.st.phone = Some(pd);
        self.st.page = PageKind::Shelf;
        self.expand();
    }

    fn close_phone(&mut self) {
        if let Some(svc) = self.phone.take() {
            svc.stop();
        }
        if matches!(self.st.phone.as_ref().map(|p| &p.view), Some(PhoneView::Pairing { .. })) {
            if let Some(s) = &self.services {
                s.pair_cancel();
            }
        }
        self.st.phone = None;
        self.phone_offer.clear();
        self.maybe_schedule_collapse();
        self.request_frame();
    }

    /// Minute tick: nobody has used the link for a while, so close it.
    fn close_idle_phone(&mut self) {
        let idle = self.phone.as_ref().is_some_and(|svc| !svc.busy() && svc.idle_secs() >= PHONE_IDLE_S);
        let quiet = self.st.phone.as_ref().is_some_and(|p| p.ask.is_none() && p.transfer.is_none());
        if idle && quiet {
            pinfo!("phone drop: closed after {:.0} minutes without a phone", PHONE_IDLE_S / 60.0);
            self.close_phone();
        }
    }

    /// Keep the files a phone can save in step with the Shelf.
    fn sync_phone_offer(&mut self) {
        let Some(svc) = &self.phone else { return };
        let paths = self.st.store.shelf.paths();
        if paths != self.phone_offer {
            svc.set_offer(paths.iter().map(PathBuf::from).collect());
            self.phone_offer = paths;
        }
    }

    fn on_phone(&mut self, e: PhoneEvent) {
        let now = self.st.now;
        let until = now + pages::shelf::PHONE_OUTCOME_S;
        let Some(pd) = self.st.phone.as_mut() else { return };
        match e {
            PhoneEvent::Visit { from } => {
                pd.visitor = Some(from);
                self.maybe_schedule_collapse();
            }
            PhoneEvent::Ask(a) => {
                pd.outcome = None;
                pd.visitor.get_or_insert_with(|| a.from.clone());
                let files: Vec<(String, u64)> = a.files.iter().map(|f| (f.name.clone(), f.size)).collect();
                pinfo!("phone drop: {} asks to send {}", a.from, files_label(files.len()));
                pd.ask = Some(PhoneAsk { id: a.id, from: a.from.clone(), total: a.total(), files });
                self.st.page = PageKind::Shelf;
                self.expand();
                self.st.chime();
            }
            PhoneEvent::AskEnded { id } => {
                if let Some(a) = pd.ask.take_if(|a| a.id == id) {
                    pd.outcome = Some((format!("{} stopped waiting", a.from), false, until));
                }
                self.maybe_schedule_collapse();
            }
            PhoneEvent::Progress { id, file, files, done, total } => match pd.transfer.as_mut() {
                Some(t) if t.id == id => {
                    t.file = file;
                    t.files = files;
                    t.done = done;
                    t.total = total;
                }
                _ => {
                    let from = pd.visitor.clone().unwrap_or_else(|| "Phone".into());
                    pd.transfer = Some(PhoneTransfer { id, from, file, files, done, total });
                }
            },
            PhoneEvent::Received { from, paths, .. } => {
                pd.transfer = None;
                let n = paths.len();
                let title = format!("{} from {from} {} on the Shelf", files_label(n), if n == 1 { "is" } else { "are" });
                pd.outcome = Some((title.clone(), true, until));
                let added: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                self.st.store.shelf.add_paths(&added, self.st.unix);
                for p in added {
                    self.st.cmds.push(Command::LoadThumb(p));
                }
                self.st.save();
                pinfo!("phone drop: {} from {from}", files_label(n));
                if !self.expanded {
                    self.st.notify(Icon::Phone, palette::GREEN, title, "Open the Shelf to see them", 6.0, Some(NoticeAction::OpenPage(PageKind::Shelf)));
                }
                self.st.chime();
                self.maybe_schedule_collapse();
            }
            PhoneEvent::Failed { from, reason, detail, .. } => {
                pd.transfer = None;
                pd.outcome = Some((format!("Nothing kept from {from}. {reason}."), false, until));
                pwarn!("phone drop: transfer from {from} failed: {reason} {detail}");
                self.maybe_schedule_collapse();
            }
        }
    }

    // ------------------------------------------------------------ paired phones

    fn pair_cmd(&mut self, c: PairCmd) {
        let now = self.st.now;
        match c {
            PairCmd::Begin => {
                let r = match &self.services {
                    Some(s) => s.pair_begin(),
                    None => Err("Pairing is off in the self-test.".into()),
                };
                let Some(pd) = self.st.phone.as_mut() else { return };
                pd.outcome = None;
                match r {
                    Ok(url) => {
                        pinfo!("pair drop: showing a pairing code");
                        pd.view = PhoneView::Pairing { qr: QrMatrix::encode(&url), url, until: now + poni_core::pairdrop::meet::PAIRING_FOR.as_secs_f64() };
                    }
                    Err(e) => {
                        pwarn!("pair drop: {e}");
                        pd.outcome = Some((e, false, now + pages::shelf::PHONE_OUTCOME_S));
                    }
                }
            }
            PairCmd::Back => {
                if matches!(self.st.phone.as_ref().map(|p| &p.view), Some(PhoneView::Pairing { .. })) {
                    if let Some(s) = &self.services {
                        s.pair_cancel();
                    }
                }
                if let Some(pd) = self.st.phone.as_mut() {
                    pd.view = PhoneView::Lan;
                }
            }
            PairCmd::List => {
                if matches!(self.st.phone.as_ref().map(|p| &p.view), Some(PhoneView::Pairing { .. })) {
                    if let Some(s) = &self.services {
                        s.pair_cancel();
                    }
                }
                if let Some(pd) = self.st.phone.as_mut() {
                    pd.view = PhoneView::Paired;
                }
            }
            PairCmd::Remove(room) => {
                if let Some(s) = &self.services {
                    s.pair_remove(&room);
                }
                if let Some(i) = self.st.paired.iter().position(|p| p.room == room) {
                    let p = self.st.paired.remove(i);
                    pinfo!("pair drop: removed a paired phone");
                    if let Some(pd) = self.st.phone.as_mut() {
                        pd.outcome = Some((format!("{} can't send to this PC any more", p.name), false, now + pages::shelf::PHONE_OUTCOME_S));
                        pd.outcome_line = Some("Pair it again any time from Pair a phone.".into());
                    }
                }
            }
        }
        self.request_frame();
    }

    /// Keep the files paired phones may save in step with the Shelf.
    fn sync_pair_offer(&mut self) {
        let Some(svc) = &self.services else { return };
        let paths = self.st.store.shelf.paths();
        if self.pair_offer.as_ref() != Some(&paths) {
            svc.pair_shelf(paths.iter().map(PathBuf::from).collect());
            self.pair_offer = Some(paths);
        }
    }

    fn on_paired(&mut self, e: MeetEvent) {
        let now = self.st.now;
        let until = now + pages::shelf::PHONE_OUTCOME_S;
        match e {
            MeetEvent::Pairs(list) => self.st.paired = paired_phones(list),
            MeetEvent::Server { reachable } => {
                if self.st.pair_server.is_some() || !reachable {
                    pinfo!("pair drop: meeting server {}", if reachable { "reachable again" } else { "unreachable" });
                }
                self.st.pair_server = Some(reachable);
            }
            MeetEvent::Paired { name, .. } => {
                pinfo!("pair drop: a phone finished pairing");
                if let Some(pd) = self.st.phone.as_mut() {
                    pd.view = PhoneView::Lan;
                    pd.outcome = Some((format!("{name} is paired"), true, until));
                    pd.outcome_line = Some("It can now send from any network, even with this panel closed.".into());
                }
                if !self.hovering {
                    // The island closes now that nothing waits: say it on the pill.
                    self.st.notify(Icon::Phone, palette::GREEN, format!("{name} is paired"), "It can send from any network now", 6.0, Some(NoticeAction::OpenPage(PageKind::Shelf)));
                }
                self.st.chime();
                self.maybe_schedule_collapse();
            }
            MeetEvent::Phone { phone, ev, .. } => match ev {
                PeerEvent::Hello { .. } => pinfo!("pair drop: a paired phone connected"),
                PeerEvent::Progress { files, done: 0, .. } => {
                    if !self.expanded {
                        self.st.notify(Icon::Phone, palette::GREEN, format!("{phone} is sending {}", files_label(files)), "They go straight onto the Shelf", 4.0, None);
                    }
                }
                PeerEvent::Progress { .. } => {}
                PeerEvent::Received { paths } => {
                    let n = paths.len();
                    let title = format!("{} from {phone} {} on the Shelf", files_label(n), if n == 1 { "is" } else { "are" });
                    let added: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                    self.st.store.shelf.add_paths(&added, self.st.unix);
                    for p in added {
                        self.st.cmds.push(Command::LoadThumb(p));
                    }
                    self.st.save();
                    pinfo!("pair drop: {} from a paired phone", files_label(n));
                    if let Some(pd) = self.st.phone.as_mut() {
                        pd.outcome = Some((title.clone(), true, until));
                        pd.outcome_line = None;
                    }
                    if !self.expanded {
                        self.st.notify(Icon::Phone, palette::GREEN, title, "Open the Shelf to see them", 6.0, Some(NoticeAction::OpenPage(PageKind::Shelf)));
                    }
                    self.st.chime();
                    self.maybe_schedule_collapse();
                }
                PeerEvent::Failed { reason, detail } => {
                    pwarn!("pair drop: a send from a paired phone failed: {reason} {detail}");
                    if !self.expanded {
                        self.st.notify(Icon::Phone, palette::TEXT, format!("Nothing kept from {phone}"), format!("{reason}."), 6.0, None);
                    } else if let Some(pd) = self.st.phone.as_mut() {
                        pd.outcome = Some((format!("Nothing kept from {phone}. {reason}."), false, until));
                        pd.outcome_line = None;
                    }
                }
                PeerEvent::Ended { .. } => {}
            },
        }
        self.request_frame();
    }

    fn save_now(&mut self) {
        if !self.store_writable {
            pwarn!("data.json couldn't be read at start; not overwriting it");
            return;
        }
        if let Err(e) = save_json_atomic(&paths::store_path(), &self.st.store) {
            pwarn!("saving data failed: {e}");
        }
    }

    // ------------------------------------------------------------ self-test hooks

    /// Self-test only: render as if the monitor had `dpi` (120 = 125 %, 144 = 150 %, 192 = 200 %).
    pub fn selftest_set_dpi(&mut self, dpi: u32) {
        let dpi = dpi.clamp(96, 480);
        self.monitor.dpi = dpi;
        self.set_dpi(dpi);
        self.request_frame();
    }

    pub fn selftest_set_expanded(&mut self, on: bool) {
        if on {
            self.expand();
        } else {
            self.collapse();
        }
    }

    /// Self-test: whether the island is open.
    pub fn selftest_expanded(&self) -> bool {
        self.expanded
    }

    /// Self-test: a maximized window across the top of the island's monitor
    /// (what the full-screen watcher reports for one), or no window there.
    pub fn selftest_window_under(&mut self, under: bool) {
        let m = &self.monitor;
        let px = (TOP_BAND * self.gfx.scale()).ceil() as i32;
        self.top_windows = if under { vec![[m.rect.left, m.top(), m.rect.right, m.top() + px]] } else { Vec::new() };
    }

    /// Self-test: what the closed island shows now, and whether it stepped aside.
    pub fn selftest_mode(&self) -> (Mode, bool) {
        (self.mode, self.st.aside)
    }

    /// Self-test only: start the real Phone drop service, fetch its page from
    /// the network address it picked, and stop it. Returns (ok, detail).
    pub fn selftest_phone_drop(&mut self) -> (bool, String) {
        match services::phonedrop::PhoneDrop::start(self.sink.clone(), Vec::new()) {
            Err(e) => (false, e),
            Ok((svc, url)) => {
                let r = selftest::fetch_phone_page(&url);
                svc.stop();
                r
            }
        }
    }

    /// The Settings window is open.
    pub fn settings_window_open(&self) -> bool {
        self.settings_win.is_some()
    }

    /// The Settings window on `section`, light or dark, opened if it isn't:
    /// its pixels (premultiplied BGRA) and their size.
    pub fn selftest_settings_shot(&mut self, section: Section, light: bool) -> (i32, i32, Vec<u8>) {
        let mut deferred = Vec::new();
        if self.settings_win.is_none() {
            self.open_settings_window(Some(section), &mut deferred);
        }
        self.st.now = self.st.now.max(clock::mono());
        let now = self.st.now;
        let Some(w) = self.settings_win.as_mut() else { return (0, 0, Vec::new()) };
        w.view.show_section(section);
        w.view.input.mouse = None;
        w.set_light(light);
        let _ = w.paint(&mut self.st, now, None, true);
        w.take_capture()
    }

    pub fn selftest_close_settings(&mut self) {
        self.close_settings_window();
    }

    /// Draw the Settings window `n` times: whole (`only` None, as after a
    /// click) or only a part (as a frame of a glide): each frame's time to
    /// draw and show (ms), sorted.
    pub fn selftest_settings_frames(&mut self, n: usize, only: Option<Rect>) -> Vec<f64> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            self.st.now = self.st.now.max(clock::mono());
            let now = self.st.now;
            let Some(w) = self.settings_win.as_mut() else { break };
            let t = std::time::Instant::now();
            let _ = w.paint(&mut self.st, now, only, false);
            out.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        out.sort_by(|a, b| a.total_cmp(b));
        out
    }

    /// Film the Settings window as a person uses it (`settings_host::film`)
    /// on this monitor, at `hz`. Its clicks change a setting: it goes back
    /// as it was, unsaved, afterwards.
    pub fn selftest_settings_film(&mut self, hz: f64, on_frame: impl FnMut(usize, i32, i32, &[u8], Option<RECT>)) -> Option<settings_host::Film> {
        let (before, queued) = (self.st.settings.clone(), self.st.cmds.len());
        let film = settings_host::film(&mut self.st, self.monitor.work, self.gfx.dpi.round() as u32, hz, on_frame);
        self.st.settings = before;
        self.st.cmds.truncate(queued);
        self.st.now = clock::mono();
        film.inspect_err(|e| pwarn!("selftest: the Settings window's film couldn't open its windows ({e})")).ok()
    }

    /// The scale the Settings window draws at.
    pub fn selftest_settings_scale(&self) -> f32 {
        self.settings_win.as_ref().map_or(1.0, |w| w.scale())
    }

    /// Where its card is in its window (DIPs).
    pub fn selftest_settings_card(&self) -> Rect {
        self.settings_win.as_ref().map_or(settings_host::card_rect(crate::settings_window::CARD_H), |w| w.card())
    }

    pub fn selftest_settled(&self) -> bool {
        self.island.settled() && self.target_mode() == self.mode && self.page_anim.is_none() && self.outgoing.is_none() && !self.glass_moving
    }

    /// Self-test: the frame just drawn left the frame clock running, so
    /// something moves or asked for more frames (false = the app rests,
    /// drawing nothing until an event or a timer wakes it).
    pub fn selftest_frames_wanted(&self) -> bool {
        self.clock.active()
    }

    /// Self-test, Glass theme: `px` (BGRA, the window's size) is what's under
    /// the window, and Windows is in light (`app_light`) or dark mode.
    pub fn selftest_glass_backdrop(&mut self, px: Vec<u8>, w: i32, h: i32, app_light: bool) {
        self.glass.app_light = app_light;
        self.glass.inject(px, w, h, &mut self.gfx);
    }

    /// Self-test: a new scene starts (the glass takes its side at once).
    pub fn selftest_glass_reseed(&mut self) {
        self.glass.reseed();
    }

    /// Self-test: the lens strength, and whether the glass shows the backdrop.
    pub fn selftest_glass_switches(&mut self, lens: f32, use_copy: bool) {
        self.glass.lens = lens;
        self.glass.use_copy = use_copy;
    }

    /// Self-test: the last frame's glass came from the shader, the backdrop
    /// is on the GPU, and the look content was painted in.
    pub fn selftest_glass_state(&self) -> (bool, bool, &'static poni_core::look::Look) {
        (self.gfx.glass_drew(), self.gfx.glass_has_copy(), self.gfx.look())
    }

    /// Self-test: the captured rectangle (surface pixels).
    pub fn selftest_capture_rect(&self) -> RECT {
        self.capture_rect
    }

    /// Self-test: frames are drawn by Microsoft's software rasterizer, not a GPU.
    pub fn selftest_software_gpu(&self) -> bool {
        self.gfx.software_gpu()
    }

    /// Render a frame right now (bypassing the clock) and return the pixels
    /// of the island's canvas (island, shoulders and hit margin) and where
    /// that canvas sits on screen.
    pub fn selftest_capture(&mut self) -> (i32, i32, Vec<u8>, (i32, i32)) {
        let mut d = Vec::new();
        self.capture_next = true;
        self.frame(&mut d, None);
        let r = self.capture_rect;
        (r.right - r.left, r.bottom - r.top, self.gfx.take_capture(), (self.surface.x + r.left, self.surface.y + r.top))
    }

    /// The window's screen rectangle as laid out (left, top, width, height).
    pub fn selftest_surface(&self) -> (i32, i32, i32, i32) {
        (self.surface.x, self.surface.y, self.surface.w, self.surface.h)
    }

    pub fn renderer(&self) -> &'static str {
        self.renderer_name()
    }

    pub fn selftest_hover(&mut self, p: Option<Point>) {
        self.input.mouse = p;
        self.hovering = p.is_some();
    }

    /// Deliver the edge hover and its dwell synchronously, independent of
    /// where the desktop's physical pointer happens to be during a test.
    pub fn selftest_edge_hover(&mut self) -> bool {
        let p = Point::new(self.cx, 1.0);
        if !self.hit_mask().contains(p) { return false; }
        self.handle_island(WM_MOUSEMOVE, WPARAM(0), self.selftest_lparam(p), &mut Vec::new());
        if self.hover_arm.is_none() { return false; }
        self.on_timer(TIMER_HOVER);
        self.expanded && !self.quick_hidden
    }

    /// The middle of a widget drawn in the last frame, found by its id.
    pub fn selftest_hit_center(&self, id: crate::ui::WidgetId) -> Option<Point> {
        self.hits.iter().find(|h| h.id == id).map(|h| h.rect.center())
    }

    pub fn selftest_click(&mut self, p: Point) {
        self.input.mouse = Some(p);
        if let Some(h) = self.hit_at(p) {
            self.input.clicked = Some((h.id, MouseButton::Left));
        }
    }

    /// A press and release at `p` (DIPs) through the island's own mouse
    /// messages, for what acts at mouse-down (`selftest_click` only sets the
    /// click). Returns whether the island opened.
    pub fn selftest_press(&mut self, p: Point) -> bool {
        let s = self.gfx.scale();
        let (x, y) = ((p.x * s).round() as i32 & 0xffff, (p.y * s).round() as i32 & 0xffff);
        let lp = LPARAM(((y << 16) | x) as isize);
        // Nothing a left press defers (the right button's menu is what does).
        let mut deferred = Vec::new();
        self.handle_island(WM_LBUTTONDOWN, WPARAM(0), lp, &mut deferred);
        self.handle_island(WM_LBUTTONUP, WPARAM(0), lp, &mut deferred);
        self.expanded
    }

    /// A press on the island at `p` (DIPs), a move `dx` DIPs sideways and
    /// the release there, through the island's own mouse messages. Returns
    /// whether the island opened.
    pub fn selftest_drag(&mut self, p: Point, dx: f32) -> bool {
        let s = self.gfx.scale();
        let lp = |p: Point| LPARAM(((((p.y * s).round() as i32 & 0xffff) << 16) | ((p.x * s).round() as i32 & 0xffff)) as isize);
        let to = Point::new(p.x + dx, p.y);
        let mut deferred = Vec::new();
        self.handle_island(WM_LBUTTONDOWN, WPARAM(0), lp(p), &mut deferred);
        self.handle_island(WM_MOUSEMOVE, WPARAM(0x0001), lp(to), &mut deferred);
        self.handle_island(WM_LBUTTONUP, WPARAM(0), lp(to), &mut deferred);
        self.expanded
    }

    /// The left button goes down at `p` (window DIPs) and stays down.
    pub fn selftest_button_down(&mut self, p: Point) {
        let lp = self.selftest_lparam(p);
        self.handle_island(WM_LBUTTONDOWN, WPARAM(0), lp, &mut Vec::new());
    }

    /// The pointer moves to `p` with the left button down.
    pub fn selftest_move(&mut self, p: Point) {
        let lp = self.selftest_lparam(p);
        self.handle_island(WM_MOUSEMOVE, WPARAM(0x0001), lp, &mut Vec::new());
    }

    /// The left button comes up at `p`.
    pub fn selftest_button_up(&mut self, p: Point) {
        let lp = self.selftest_lparam(p);
        self.handle_island(WM_LBUTTONUP, WPARAM(0), lp, &mut Vec::new());
    }

    fn selftest_lparam(&self, p: Point) -> LPARAM {
        let s = self.gfx.scale();
        LPARAM(((((p.y * s).round() as i32 & 0xffff) << 16) | ((p.x * s).round() as i32 & 0xffff)) as isize)
    }

    /// The island's centre, DIPs from its monitor's left edge.
    pub fn selftest_island_centre(&self) -> f32 {
        (self.surface.x - self.monitor.rect.left) as f32 / self.gfx.scale() + self.cx
    }

    /// The island's monitor's width in DIPs.
    pub fn selftest_monitor_width(&self) -> f32 {
        (self.monitor.rect.right - self.monitor.rect.left) as f32 / self.gfx.scale()
    }

    /// Room the island keeps beside its body (shoulders and hit margin, or the pill's shadow).
    pub fn selftest_side_room(&self) -> f32 {
        self.island.side_room()
    }

    /// The island body in window DIPs (where clicks land).
    pub fn island_body(&self) -> Rect {
        self.island.body_rect_at(self.cx)
    }

    /// The island body relative to the last captured frame (DIPs).
    pub fn island_body_in_capture(&self) -> Rect {
        let s = self.gfx.scale();
        let r = self.capture_rect;
        self.island.body_rect_at(self.cx).offset(-(r.left as f32) / s, -(r.top as f32) / s)
    }

    pub fn scale(&self) -> f32 {
        self.gfx.scale()
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

/// Only themes without a fixed accent follow Windows.
fn theme_accent(theme: Theme) -> Color {
    if let Some(accent) = poni_core::look::of(theme).accent {
        accent
    } else if theme == Theme::Glass {
        services::system_accent_base().unwrap_or(palette::BLUE)
    } else {
        services::system_accent().unwrap_or(palette::BLUE)
    }
}

/// The island's current content: a page (expanded) or the collapsed activity.
/// Returns (repaint, anim, focus, live) as requested by the drawing code.
#[allow(clippy::too_many_arguments)]
fn draw_content(
    c: &mut Canvas,
    input: &mut Input,
    hits: &mut Vec<Hit>,
    st: &mut AppState,
    mode: Mode,
    lay: Rect,
    body: Rect,
    transition: Option<pages::PageTransition>,
    now: f64,
) -> (bool, bool, Option<bool>, bool) {
    let mut ui = Ui::new(c, input, hits, now);
    match mode {
        Mode::Expanded(page) => pages::draw_expanded(&mut ui, st, lay, page, transition),
        _ => activities::draw(&mut ui, st, &mode, body),
    }
    (ui.repaint_requested(), ui.anim_requested(), ui.focus_request(), ui.live_requested())
}

/// DWM's (refreshes, frames composed, frames missed) counters, if available.
fn dwm_counters() -> Option<(u64, u64, u64)> {
    use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    let mut info = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.ok()?;
    Some((info.cRefresh, info.cFrame, info.cFramesMissed))
}

/// The window's size in pixels for an island body up to `body_w`×`body_h`
/// DIPs at `scale`, on a monitor `mon_w` pixels wide: room for the spring's
/// overshoot, and the island's own room around the body (Classic: the
/// shoulders and hit margin; floating: the gap above, the shadow's room
/// beside and below).
fn surface_size(island: &Island, body_w: f32, body_h: f32, scale: f32, mon_w: i32) -> (i32, i32) {
    let mut w = ((body_w * OVERSHOOT + 2.0 * island.side_room()) * scale).ceil() as i32;
    // An even margin on both sides puts the centre on the monitor's centre.
    if (mon_w - w) % 2 != 0 {
        w += 1;
    }
    // The gap the island rests at, not where an outline sliding into or out
    // of it is now: the window never resizes during that motion.
    let top = if island.floating() { pill::TOP_GAP } else { 0.0 };
    let h = ((body_h * OVERSHOOT + island.bottom_room() + top) * scale).ceil() as i32;
    (w, h)
}

/// Where the island window takes the mouse (DIPs, window space). Open: the
/// whole canvas, a forgiving margin around the panel. Collapsed: the
/// island's own outline. While it floats (the Pill theme) the gap above it
/// takes the mouse too, down to the pill's middle, so a pointer thrown at
/// the top edge lands on it as it lands on Classic's island; beside and
/// below the pill (its shadow) clicks pass through. The Hidden idle style's
/// invisible island takes it only in a band at the top edge as tall as its
/// body, as Classic's hidden strip does, so what sits under the gap keeps
/// its clicks. The GPU renderer pushes this as the window's hit mask; the
/// software renderer paints it at alpha 1/255 under the island.
fn hit_mask_for(island: &Island, cx: f32, expanded: bool, hidden: bool) -> HitMask {
    if expanded {
        return HitMask { rect: Some(island.canvas_rect_at(cx)), notch: None, pill: None };
    }
    let body = island.body_rect_at(cx);
    if !island.floating() {
        return HitMask { rect: None, notch: Some((body, island.current().r, SHOULDER)), pill: None };
    }
    if hidden {
        return HitMask { rect: Some(Rect::new(body.x, 0.0, body.w, body.h)), notch: None, pill: None };
    }
    let gap = island.hover_rect_at(cx);
    HitMask { rect: Some(Rect::new(gap.x, gap.y, gap.w, body.y + body.h / 2.0 - gap.y)), notch: None, pill: Some((body, island.current().r)) }
}

/// Name of a morph for the motion log.
fn motion_name(from: &Mode, to: &Mode) -> &'static str {
    match (from, to) {
        (Mode::Expanded(_), Mode::Expanded(_)) => "page",
        (_, Mode::Expanded(_)) => "expand",
        (Mode::Expanded(_), _) => "collapse",
        _ => "pill",
    }
}

/// "1 file", "3 files".
/// The panel's list: most recently used first.
fn paired_phones(pairs: Vec<poni_core::pairdrop::Pair>) -> Vec<PairedPhone> {
    let mut v: Vec<PairedPhone> = pairs.into_iter().map(|p| PairedPhone { room: p.room(), name: p.name, seen: p.seen.max(p.added) }).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.seen));
    v
}

fn files_label(n: usize) -> String {
    format!("{n} {}", if n == 1 { "file" } else { "files" })
}

// The Downloads page's commands and yt-dlp's reports.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::HIT_MARGIN;

    /// The window's centre in DIPs (any value: the geometry follows it).
    const CX: f32 = 336.6;
    const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

    #[test]
    fn nested_alt_tab_messages_keep_repeats_and_release_order() {
        let keys = [1, 1, 2, 0, 1, 0];
        APP.with(|app| {
            let _busy = app.borrow_mut();
            for key in keys {
                unsafe { helper_wndproc(HWND::default(), crate::events::WM_APP_SWITCH, WPARAM(key), LPARAM(0)); }
            }
        });
        let queued: Vec<_> = MISSED_SWITCH.with(|q| q.borrow_mut().drain(..).collect());
        assert_eq!(queued, keys);
    }

    fn island(g: Geom, floating: bool) -> Island {
        let mut i = Island::new(g);
        i.set_floating(floating.then_some(pill::TOP_GAP));
        i
    }

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    /// The pixel centre `over_shadow` tests for the pixel at (x, y) px.
    fn px_centre(x: i32, y: i32, s: f32) -> Point {
        pt((x as f32 + 0.5) / s, (y as f32 + 0.5) / s)
    }

    #[test]
    fn game_mouse_blocks_both_buttons_only_on_the_readout() {
        assert_eq!(game_mouse_reply(GAME_READOUT, WM_NCHITTEST), Some(LRESULT(HTTRANSPARENT as isize)));
        for msg in [WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONDBLCLK, WM_RBUTTONUP, WM_CONTEXTMENU] {
            assert_eq!(game_mouse_reply(GAME_READOUT, msg), Some(LRESULT(0)));
            for mode in [Mode::Idle, Mode::Expanded(PageKind::System), Mode::Activity(activities::Activity::Recording)] {
                assert_eq!(game_mouse_reply(mode, msg), None);
            }
        }
        assert_eq!(game_mouse_reply(GAME_READOUT, WM_APP_FRAME), None);
    }

    #[test]
    #[ignore = "requires a Windows desktop, creates a hidden layered window"]
    fn game_mouse_releases_capture_and_restores_the_window_style() {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), w!(""),
                WS_POPUP, 0, 0, 1, 1, None, None, None, None,
            ).unwrap();
            let initial = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetCapture(hwnd);
            assert_eq!(GetCapture(), hwnd);
            set_game_click_through(hwnd, true);
            assert_ne!(GetCapture(), hwnd);
            assert_eq!(GetWindowLongPtrW(hwnd, GWL_EXSTYLE), initial | WS_EX_TRANSPARENT.0 as isize);
            set_game_click_through(hwnd, false);
            assert_eq!(GetWindowLongPtrW(hwnd, GWL_EXSTYLE), initial);
            DestroyWindow(hwnd).unwrap();
        }
    }

    #[test]
    fn classic_hangs_from_the_edge() {
        let i = island(Geom::new(84.0, 30.0, 14.0), false);
        let body = i.body_rect_at(CX);
        assert_eq!(body, Rect::new(CX - 42.0, 0.0, 84.0, 30.0));
        assert_eq!(i.hover_rect_at(CX), body, "Classic hovers on its body");
        let side = SHOULDER + HIT_MARGIN;
        assert_eq!(i.canvas_rect_at(CX), Rect::new(CX - 42.0 - side, 0.0, 84.0 + 2.0 * side, 30.0 + HIT_MARGIN));
        assert_eq!((i.top(), i.side_room(), i.bottom_room()), (0.0, side, HIT_MARGIN));
    }

    #[test]
    fn pill_floats_below_the_edge() {
        let i = island(Geom::new(152.0, 32.0, 16.0), true);
        let (gap, side, below) = (pill::TOP_GAP, i.side_room(), i.bottom_room());
        assert!(i.floating() && i.top() == gap && side > 0.0 && below > 0.0, "room for the gap and the shadow");
        let body = i.body_rect_at(CX);
        assert_eq!(body, Rect::new(CX - 76.0, gap, 152.0, 32.0));
        assert_eq!(i.hover_rect_at(CX), Rect::new(CX - 76.0, 0.0, 152.0, gap + 32.0), "the gap above it and the body");
        assert_eq!(i.canvas_rect_at(CX), Rect::new(CX - 76.0 - side, 0.0, 152.0 + 2.0 * side, gap + 32.0 + below));
    }

    #[test]
    fn classic_masks_are_unchanged() {
        let i = island(Geom::new(84.0, 30.0, 14.0), false);
        let body = i.body_rect_at(CX);
        assert_eq!(hit_mask_for(&i, CX, false, false), HitMask { rect: None, notch: Some((body, 14.0, SHOULDER)), pill: None });
        // Hidden is Classic's own strip there, with its shoulders.
        assert_eq!(hit_mask_for(&i, CX, false, true), HitMask { rect: None, notch: Some((body, 14.0, SHOULDER)), pill: None });
        assert_eq!(hit_mask_for(&i, CX, true, false), HitMask { rect: Some(i.canvas_rect_at(CX)), notch: None, pill: None });
    }

    #[test]
    fn pill_takes_the_gap_not_its_shadow() {
        let i = island(Geom::new(152.0, 32.0, 16.0), true);
        let body = i.body_rect_at(CX);
        let m = hit_mask_for(&i, CX, false, false);
        assert_eq!(m.pill, Some((body, 16.0)));
        // A pointer thrown at the top edge: anywhere above the pill.
        for x in [body.x + 0.1, CX, body.right() - 0.1] {
            assert!(m.contains(pt(x, 0.0)), "top edge at x {x}");
            assert!(m.contains(pt(x, pill::TOP_GAP - 0.1)), "just above the pill at x {x}");
        }
        assert!(m.contains(pt(body.x + 0.5, body.y + 0.5)), "the top corners: the gap reaches the pill's middle");
        assert!(m.contains(pt(CX, body.bottom() - 0.5)), "the pill's bottom edge");
        // Beside it at the top edge, beside and below it (its shadow): through.
        assert!(!m.contains(pt(body.x - 0.5, 0.0)) && !m.contains(pt(body.right() + 0.5, 0.0)));
        for d in [0.5, 3.0, 8.0] {
            assert!(!m.contains(pt(body.x - d, body.center().y)), "beside, {d} out");
            assert!(!m.contains(pt(body.right() + d, body.center().y)), "beside, {d} out");
            assert!(!m.contains(pt(CX, body.bottom() + d)), "below, {d} down");
        }
        assert!(!m.contains(pt(body.x + 1.0, body.bottom() - 1.0)), "the round bottom corners");
    }

    #[test]
    fn pill_open_takes_the_card_its_margin_and_the_gap() {
        let i = island(Geom::new(620.0, 216.0, 40.0), true);
        let canvas = i.canvas_rect_at(CX);
        let m = hit_mask_for(&i, CX, true, false);
        assert_eq!(m, HitMask { rect: Some(canvas), notch: None, pill: None });
        let body = i.body_rect_at(CX);
        assert!(m.contains(pt(CX, 0.0)), "the gap above the card");
        assert!(m.contains(pt(body.x - i.side_room() + 0.5, body.center().y)), "the margin beside it");
        assert!(m.contains(pt(CX, body.bottom() + i.bottom_room() - 0.5)), "the margin below it");
        assert!(!m.contains(pt(canvas.right() + 0.5, body.center().y)) && !m.contains(pt(CX, canvas.bottom() + 0.5)));
    }

    #[test]
    fn hidden_pill_takes_a_band_at_the_edge() {
        // Classic's hidden strip (150 x 5, drawn at least 8 tall), floating:
        // the mouse finds it at the top edge in a band as tall as Classic's,
        // not down the gap and the invisible body under it.
        let i = island(Geom::new(150.0, 5.0, 2.5), true);
        let classic = island(Geom::new(150.0, 5.0, 2.5), false).body_rect_at(CX);
        let body = i.body_rect_at(CX);
        let m = hit_mask_for(&i, CX, false, true);
        assert_eq!(m, HitMask { rect: Some(Rect::new(classic.x, 0.0, classic.w, classic.h)), notch: None, pill: None });
        assert!(m.contains(pt(CX, 0.0)) && m.contains(pt(body.x + 0.1, classic.h - 0.1)));
        assert!(!m.contains(pt(CX, classic.h)) && !m.contains(pt(CX, body.center().y)), "below the band, the invisible body included");
    }

    #[test]
    fn pixels_at_every_scale() {
        // What over_shadow sees, pixel by pixel, at 100 / 125 / 150 / 200 %:
        // every pixel row of the gap above the pill takes the mouse, the
        // pixels beside and under the pill don't.
        let i = island(Geom::new(84.0, 32.0, 16.0), true);
        let body = i.body_rect_at(CX);
        let m = hit_mask_for(&i, CX, false, false);
        for s in SCALES {
            let x = (CX * s) as i32;
            let top_px = (pill::TOP_GAP * s).round() as i32;
            assert_eq!(top_px as f32, pill::TOP_GAP * s, "the gap is whole pixels at {s}");
            for y in 0..top_px {
                assert!(m.contains(px_centre(x, y, s)), "gap row {y} at {s}");
            }
            let mid = ((body.y + body.h / 2.0) * s) as i32;
            let left = (body.x * s).floor() as i32 - 1;
            let right = (body.right() * s).ceil() as i32;
            assert!(!m.contains(px_centre(left, mid, s)) && !m.contains(px_centre(right, mid, s)), "beside at {s}");
            assert!(m.contains(px_centre(left + 2, mid, s)) && m.contains(px_centre(right - 2, mid, s)), "inside the ends at {s}");
            let below = (body.bottom() * s).ceil() as i32;
            assert!(!m.contains(px_centre(x, below, s)) && m.contains(px_centre(x, below - 1, s)), "the bottom edge at {s}");
            assert!(m.contains(px_centre(x, 0, s)), "the top edge at {s}");
        }
    }

    #[test]
    fn window_room_follows_the_theme_and_comes_back() {
        // A theme switch lays the window out again: Pill grows it for the gap
        // (and needs less room beside: no shoulders), Classic gets its exact
        // size back.
        let mut i = island(Geom::new(84.0, 30.0, 14.0), false);
        for s in SCALES {
            for mon_w in [1920, 1366, 2560, 3841] {
                let classic = surface_size(&i, 620.0, 400.0, s, mon_w);
                // The formula Classic has always laid out with.
                let mut w = ((620.0 * OVERSHOOT + 2.0 * (SHOULDER + HIT_MARGIN)) * s).ceil() as i32;
                if (mon_w - w) % 2 != 0 {
                    w += 1;
                }
                assert_eq!(classic, (w, ((400.0 * OVERSHOOT + HIT_MARGIN) * s).ceil() as i32), "Classic at {s} on {mon_w}");
                assert_eq!((mon_w - classic.0) % 2, 0, "centred on whole pixels");

                i.set_floating(Some(pill::TOP_GAP));
                let floating = surface_size(&i, 620.0, 400.0, s, mon_w);
                let want_h = ((400.0 * OVERSHOOT + i.bottom_room() + pill::TOP_GAP) * s).ceil() as i32;
                assert_eq!(floating.1, want_h, "Pill has room for the gap at {s}");
                assert_eq!((mon_w - floating.0) % 2, 0);
                i.set_floating(None);
                assert_eq!(surface_size(&i, 620.0, 400.0, s, mon_w), classic, "back to Classic at {s} on {mon_w}");
            }
        }
    }
}

/// The island's edge as a polyline, `inset` inside it: the two sides and the
/// rounded bottom of the notch (not its flat top, which is flush with the
/// screen), or the whole loop of the floating pill. `closed` says which.
fn glow_outline(body: Rect, radius: f32, floating: bool, inset: f32) -> (Vec<(f32, f32)>, bool) {
    let r = radius.min(body.h).min(body.w / 2.0).max(1.0);
    let ri = (r - inset).max(1.0);
    let (x0, x1, y0, y1) = (body.x + inset, body.right() - inset, body.y + inset, body.bottom() - inset);
    let mut p: Vec<(f32, f32)> = Vec::new();
    let arc = |p: &mut Vec<(f32, f32)>, cx: f32, cy: f32, from: f32, to: f32| {
        for k in 0..=12 {
            let a = from + (to - from) * k as f32 / 12.0;
            p.push((cx + ri * a.cos(), cy + ri * a.sin()));
        }
    };
    let pi = std::f32::consts::PI;
    if floating {
        // Clockwise from the top edge's left end.
        arc(&mut p, x0 + ri, y0 + ri, 1.5 * pi, 2.0 * pi);
        arc(&mut p, x1 - ri, y0 + ri, 0.0, 0.5 * pi);
        arc(&mut p, x1 - ri, y1 - ri, 0.5 * pi, pi);
        arc(&mut p, x0 + ri, y1 - ri, pi, 1.5 * pi);
        (p, true)
    } else {
        let top = SHOULDER.min(body.h);
        p.push((x0, top));
        arc(&mut p, x0 + ri, y1 - ri, pi, 0.5 * pi);
        arc(&mut p, x1 - ri, y1 - ri, 0.5 * pi, 0.0);
        p.push((x1, top));
        (p, false)
    }
}

/// The point `s` along a polyline, or `None` past its end.
fn along(points: &[(f32, f32)], lens: &[f32], s: f32) -> Option<(f32, f32)> {
    let total = *lens.last()?;
    if !(0.0..=total).contains(&s) {
        return None;
    }
    let i = lens.partition_point(|&l| l < s).clamp(1, points.len() - 1);
    let (a, b) = (points[i - 1], points[i]);
    let span = (lens[i] - lens[i - 1]).max(1e-4);
    let t = (s - lens[i - 1]) / span;
    Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
}

/// Lights drawn over the island after its background.
fn draw_glow(canvas: &mut Canvas<'_>, body: Rect, radius: f32, floating: bool, settings: &Settings, accent: Color, now: f64) {
    use poni_core::svgpath::Seg;
    let style = settings.glow;
    let tint = settings.glow_color.rgb().map_or(accent, Color::hex);
    let width = settings.glow_width.px();
    let speed = settings.glow_speed.factor();
    let hue = |h: f64| -> Color {
        let h = h.rem_euclid(1.0) * 6.0;
        let x = 1.0 - (h % 2.0 - 1.0).abs();
        let (r, g, b) = match h as u32 {
            0 => (1.0, x, 0.0),
            1 => (x, 1.0, 0.0),
            2 => (0.0, 1.0, x),
            3 => (0.0, x, 1.0),
            4 => (x, 0.0, 1.0),
            _ => (1.0, 0.0, x),
        };
        Color::rgba(r as f32 * 0.9 + 0.1, g as f32 * 0.9 + 0.1, b as f32 * 0.9 + 0.1, 1.0)
    };
    let line_at = |canvas: &mut crate::gfx::Canvas<'_>, inset: f32, color: Color, alpha: f32, w: f32| {
        let (pts, closed) = glow_outline(body, radius, floating, inset);
        let mut segs = vec![Seg::MoveTo(pts[0].0, pts[0].1)];
        segs.extend(pts[1..].iter().map(|p| Seg::LineTo(p.0, p.1)));
        if closed {
            segs.push(Seg::Close);
        }
        let mut c = color;
        c.a = alpha;
        canvas.path(&segs, None, Some((c, w)));
    };
    let inset = width / 2.0 + 0.5;
    match style {
        GlowStyle::Off => {}
        GlowStyle::Aura => {
            // Software windows take clicks on every visible pixel. Keep a faint wash inside.
            if floating {
                let rect = pill::shape::snap(body, canvas.scale());
                canvas.push_outline_mask(&pill::shape::segments(rect, radius));
            } else {
                canvas.push_shape_mask(body, radius, SHOULDER);
            }
            let aura = poni_core::aura::Aura::new(settings, accent, body, now);
            canvas.with_alpha(0.24, |c| c.aura(&aura));
            canvas.pop_shape_mask();
        }
        GlowStyle::Steady | GlowStyle::Soft => {
            let k = if style == GlowStyle::Soft { (0.62 + 0.38 * (now * 1.5 * speed).sin()) as f32 } else { 1.0 };
            line_at(canvas, inset, tint, 0.92 * k, width);
            line_at(canvas, inset + width + 1.2, tint, 0.10 * k, width + 1.4);
        }
        GlowStyle::Rainbow => {
            line_at(canvas, inset, hue(now * 0.10 * speed), 0.92, width);
            line_at(canvas, inset + width + 1.2, hue(now * 0.10 * speed + 0.12), 0.10, width + 1.4);
        }
        GlowStyle::Chase | GlowStyle::Orbit => {
            line_at(canvas, inset, tint, 0.16, width);
            let (pts, closed) = glow_outline(body, radius, floating, inset);
            let mut lens = vec![0.0f32];
            for w in pts.windows(2) {
                let l = lens[lens.len() - 1] + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
                lens.push(l);
            }
            let total = lens[lens.len() - 1];
            // Over the flat top (no light there) the head travels unseen.
            let cycle = if closed { total } else { total + body.w };
            let heads = if style == GlowStyle::Orbit { 2 } else { 1 };
            let front = ((now * 0.22 * speed).rem_euclid(1.0) as f32) * cycle;
            let steps = 22;
            let tail = (total * 0.28).clamp(24.0, 90.0);
            for head in 0..heads {
                let at = front + head as f32 * cycle / heads as f32;
                for k in 0..steps {
                    let (sa, sb) = (at - tail * k as f32 / steps as f32, at - tail * (k + 1) as f32 / steps as f32);
                    let (sa, sb) = if closed { (sa.rem_euclid(total), sb.rem_euclid(total)) } else { (sa.rem_euclid(cycle), sb.rem_euclid(cycle)) };
                    let (Some(a), Some(b)) = (along(&pts, &lens, sa), along(&pts, &lens, sb)) else { continue };
                    if (a.0 - b.0).abs() + (a.1 - b.1).abs() > 30.0 {
                        continue;
                    }
                    let fade = 1.0 - k as f32 / steps as f32;
                    let mut c = tint;
                    c.a = 0.95 * fade * fade;
                    canvas.path(&[Seg::MoveTo(a.0, a.1), Seg::LineTo(b.0, b.1)], None, Some((c, width * (0.6 + 0.6 * fade))));
                }
            }
        }
    }
}
