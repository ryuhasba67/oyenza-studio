//! Native live window thumbnails. The popup and every DWM subscription exist
//! only while the picker or Alt+Tab switcher is open.
use crate::gfx::{Gfx, Image, TextStyle, Weight};
use crate::dock_glass::Surface;
use crate::icons::Icon;
use poni_core::geom::{Color, Point, Rect};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("Studio.Dock.Preview");

pub fn register(wndproc: crate::window::WndProc) -> Result<()> {
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(None)?.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(windows::core::Error::from_win32());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_alt_tab_alternates_even_when_focus_lags_and_another_window_is_topmost() {
        let [game, editor, pinned] = [1usize, 2, 3].map(|n| HWND(n as *mut _));
        let mut history = SwitchHistory::default();
        history.foreground(editor, 0.0);
        let mut reported = game;
        for i in 0..100 {
            let now = 1.0 + i as f64 * 0.04;
            let mut windows = [pinned, editor, game];
            let origin = history.foreground(reported, now);
            history.order(&mut windows);
            let next = windows[initial_index(&windows, origin, false)];
            assert_eq!(origin, if i % 2 == 0 { game } else { editor });
            assert_eq!(next, if i % 2 == 0 { editor } else { game });
            assert_eq!(windows[initial_index(&windows, origin, true)], pinned);
            history.activated(origin, next, now);
            reported = if i % 3 == 0 { HWND::default() } else { origin };
        }
    }

    #[test]
    fn switch_history_respects_external_focus_closed_windows_and_timeout() {
        let [a, b, c] = [1usize, 2, 3].map(|n| HWND(n as *mut _));
        let mut history = SwitchHistory::default();
        history.activated(a, b, 0.0);
        assert_eq!(history.foreground(c, 0.01), c);
        let mut windows = [a, c];
        history.order(&mut windows);
        assert_eq!(windows, [c, a]);
        assert_eq!(initial_index(&windows, b, false), 0);
        assert_eq!(initial_index(&windows, b, true), 1);
        history.activated(a, c, 1.0);
        assert_eq!(history.foreground(a, 1.5), a);
        assert_eq!(initial_index(&[a], a, false), 0);
    }

    #[test]
    #[ignore = "hidden Windows preview, measures hover damage and checks dock clearance"]
    fn preview_hover_and_dpi() {
        use poni_core::settings::DockEdge::*;
        unsafe extern "system" fn proc(hwnd: HWND, msg:u32, wp:windows::Win32::Foundation::WPARAM, lp:windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(hwnd,msg,wp,lp) }
        }
        let _ = register(proc);
        let source = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("League of Legends"), WS_POPUP,
            0,0,1600,900,None,None,GetModuleHandleW(None).unwrap(),None).unwrap() };
        let work = RECT { left:-1280, top:0, right:0, bottom:720 };
        for dpi in [96, 120, 144, 192] {
            for edge in [Bottom, Top, Left, Right] {
                let (x,y) = match edge { Left => (-1220,340), Right => (-100,340), Top => (-660,60), _ => (-660,620) };
                let anchor = RECT { left:x, top:y, right:x+40, bottom:y+40 };
                let mut p = Preview::new(&[source; 30],anchor,work,edge,dpi,None).unwrap().unwrap();
                assert_eq!(p.title_tips.as_ref().unwrap().text.len(), p.thumbs.len());
                let first = p.thumbs[0].bounds;
                p.point(first.left+5, first.top+5);
                let dirty = p.point(first.right-5, first.top+5).unwrap();
                let area = |r: RECT| (r.right-r.left)*(r.bottom-r.top);
                eprintln!("{dpi} {edge:?} hover {} px of {}", area(dirty), area(p.bounds));
                assert!(area(dirty) > 0 && area(dirty) <= p.header*p.header);
                assert!(p.point(first.right-4, first.top+4).is_none());
                for hz in [60,120,144,240] {
                    p.prepare(None,edge,None);
                    let mut frames = 0;
                    while p.advance_dock(1.0/hz as f32,true) {
                        frames += 1;
                        assert!(frames < hz/3);
                    }
                    assert!(frames > 1);
                    assert!(!p.advance_dock(1.0/hz as f32,true));
                }
                p.prepare(None,edge,None);
                assert!(!p.advance_dock(0.001,false));
                assert!(p.mark.iter().all(|a| a.value==0.0));
                let b = p.bounds;
                assert!(b.left>=work.left && b.right<=work.right && b.top>=work.top && b.bottom<=work.bottom);
                assert!(match edge {
                    Left => b.left > anchor.right, Right => b.right < anchor.left,
                    Top => b.top > anchor.bottom, _ => b.bottom < anchor.top,
                });
            }
        }
        let anchor = RECT {left:-650,top:640,right:-610,bottom:680};
        let mut p = Preview::new(&[source],anchor,work,Bottom,96,None).unwrap().unwrap();
        let popup = p.hwnd;
        p.draw_preview(None).unwrap();
        let adjacent = RECT {left:-600,right:-560,..anchor};
        let from = p.bounds;
        let mut p = Preview::new(&[source],adjacent,work,Bottom,96,Some(p)).unwrap().unwrap();
        assert_eq!(p.hwnd,popup);
        assert!(p.chrome.is_some());
        p.prepare(None,Bottom,Some(from));
        assert_eq!(p.mark[0].value,-50.0);
        assert!(p.advance_dock(1.0/60.0,true));
        if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
            p.app_icon = std::env::var("PONI_TEST_LEAGUE_UX").ok().and_then(|path| crate::dock_host::app_icon(&path));
            let r = RECT { left:0,top:0,right:p.bounds.right-p.bounds.left,bottom:p.bounds.bottom-p.bounds.top };
            for (name,light) in [("honey",false),("light",true)] {
                use poni_core::settings::Theme;
                p.theme(Surface::themed(if light { Theme::Glass } else { Theme::Honey },light),poni_core::look::HONEY_ACCENT);
                if light { p.point(p.thumbs[0].bounds.right-10,p.pad+10); }
                p.chrome.as_mut().unwrap().request_capture(r);
                p.draw_preview(None).unwrap();
                let pixels = p.chrome.as_mut().unwrap().take_capture();
                crate::png::save_pbgra(std::path::Path::new(&dir).join(format!("preview-{name}.png")),r.right as u32,r.bottom as u32,&pixels).unwrap();
            }
        }
        drop(p);
        unsafe { DestroyWindow(source).unwrap(); }
    }

    #[test]
    #[ignore = "requires a Windows desktop, uses a hidden preview window"]
    fn group_picker_keeps_every_window_and_close_hit_box() {
        unsafe extern "system" fn proc(hwnd: HWND, msg:u32, wp:windows::Win32::Foundation::WPARAM, lp:windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
            unsafe { DefWindowProcW(hwnd,msg,wp,lp) }
        }
        // The dock rendering test may already have registered the same class.
        let _ = register(proc);
        let hwnd = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW,CLASS,w!("Source"),WS_POPUP,0,0,50,50,None,None,GetModuleHandleW(None).unwrap(),None).unwrap() };
        let bounds = RECT {left:0,top:0,right:1280,bottom:720};
        let anchor = RECT { top:bounds.bottom-60, ..bounds };
        let mut p = Preview::new(&[hwnd; 30],anchor,bounds,poni_core::settings::DockEdge::Bottom,96,None).unwrap().unwrap();
        assert!(p.start_dwell(Some(1)));
        for _ in 0..100 { assert!(!p.start_dwell(Some(1))); }
        assert!(p.start_dwell(Some(2)));
        p.cancel_dwell();
        assert!(p.start_dwell(Some(2)));
        assert_eq!(p.sources.len(),30);
        assert!(p.capacity < 30);
        let first = p.thumbs[0].bounds;
        assert_eq!(p.hit(first.left+5,first.top+5),Some((0,false)));
        assert_eq!(p.hit(first.right-5,first.top+5),Some((0,true)));
        assert_eq!(p.hit(first.right-5,first.bottom-5),Some((0,false)));
        assert_eq!(p.hit(0,0),None);
        assert!(!p.select(first.right-5,first.top+5,false), "releasing over X alone must not close the window");
        p.press(first.left+5,first.top+5,false);
        assert!(!p.select(first.right-5,first.top+5,false));
        p.press(first.right-5,first.top+5,false);
        p.cancel_press();
        assert!(!p.select(first.right-5,first.top+5,false));
        p.press(first.right-5,first.top+5,false);
        assert!(p.select(first.right-5,first.top+5,false));
        p.press(first.left+5,first.top+5,true);
        assert!(p.select(first.left+5,first.top+5,true));
        p.press(first.left+5,first.top+5,true);
        p.scroll(true);
        assert!(!p.select(first.left+5,first.top+5,true));
        assert_eq!(p.page,1);
        p.draw_preview(None).unwrap();
        let files: Vec<_> = crate::fonts::pack("Mali").iter().map(|f| {
            std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("res/fonts").join(f.name)).unwrap()
        }).collect();
        assert!(p.chrome.as_ref().unwrap().install_font("Mali", &files));
        crate::fonts::select("Mali");
        p.draw_preview(None).unwrap();
        crate::gfx::clear_optional_font();
        crate::fonts::select("Outfit");
        p.scroll(false);
        assert_eq!(p.page,0);
        drop(p);
        let mut grid = Preview::make(&[hwnd; 12],bounds,bounds,poni_core::settings::DockEdge::Bottom,96,true,None).unwrap().unwrap();
        grid.focus(0,true);
        grid.move_by(-1);
        assert_eq!(grid.page*grid.capacity+grid.hot.unwrap().0,11);
        grid.move_by(1);
        assert_eq!(grid.hot.unwrap().0,0);
        grid.move_by(1);
        assert!(grid.advance_switch(1.0/144.0,true));
        assert!(!grid.advance_switch(0.1,false));
        assert_eq!(grid.selected(),Some(hwnd));
        let r = RECT { left: 0, top: 0, right: grid.bounds.right-grid.bounds.left, bottom: grid.bounds.bottom-grid.bounds.top };
        let tools = grid.tools();
        assert!(tools.windows(2).all(|p| p[0].1.right() < p[1].1.x));
        let next = tools[3].1.center();
        assert_eq!(grid.switch_point(next.x as i32, next.y as i32, true), None);
        assert_eq!(grid.hot.unwrap().0, 2);
        let back = tools[0].1.center();
        assert_eq!(grid.switch_point(back.x as i32, back.y as i32, true), Some(false));
        grid.advance_switch(0.1,false);
        grid.tool = None;
        grid.draw_preview(None).unwrap();
        grid.chrome.as_mut().unwrap().request_capture(r);
        grid.draw_preview(None).unwrap();
        let mut px = grid.chrome.as_mut().unwrap().take_capture();
        assert_eq!(px.len(), (r.right * r.bottom * 4) as usize);
        if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
            for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
            crate::png::save_rgba(std::path::Path::new(&dir).join("switch.png"), r.right as u32, r.bottom as u32, &px).unwrap();
        }
        drop(grid);
        // Exercise actual, distinct HWNDs rather than just comparing grid slots.
        let make = |title| unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, title, WS_POPUP, 0, 0, 50, 50, None, None, GetModuleHandleW(None).unwrap(), None).unwrap()
        };
        let editor = make(w!("Editor"));
        let game = make(w!("Game"));
        let order = [game, editor, hwnd];
        let mut grid = Preview::make(&order, bounds, bounds, poni_core::settings::DockEdge::Bottom, 96, true,None).unwrap().unwrap();
        grid.unfiltered = order.to_vec();
        grid.focus(initial_index(&order, game, false), true);
        assert_eq!(grid.selected(), Some(editor));
        for _ in 0..20 {
            grid.move_by(1);
            assert_eq!(grid.selected(), Some(hwnd));
            grid.move_by(-1);
            assert_eq!(grid.selected(), Some(editor));
        }
        grid.type_filter('g' as u32);
        assert_eq!(grid.selected(), Some(game));
        grid.type_filter(8);
        assert_eq!(grid.sources, order);
        grid.move_by(1);
        grid.close_selected();
        // Discard WM_CLOSE like an editor cancelling a save prompt.
        let mut msg = MSG::default();
        assert!(unsafe { PeekMessageW(&mut msg, editor, WM_CLOSE, WM_CLOSE, PM_REMOVE) }.as_bool());
        assert_eq!(grid.sources, order);
        assert_eq!(grid.unfiltered, order);
        assert_eq!(grid.selected(), Some(editor));
        grid.close_selected();
        unsafe { DestroyWindow(editor).unwrap(); }
        assert_eq!(grid.selected(), None);
        grid.prune_closed();
        assert_eq!(grid.selected(), Some(hwnd));
        assert_eq!(grid.unfiltered, [game, hwnd]);
        grid.type_filter('g' as u32);
        unsafe { DestroyWindow(game).unwrap(); }
        grid.prune_closed();
        assert!(grid.sources.is_empty());
        grid.type_filter(8);
        assert_eq!(grid.sources, [hwnd]);
        assert_eq!(grid.selected(), Some(hwnd));
        drop(grid);
        unsafe { let _ = DestroyWindow(hwnd); }
    }
}
fn cycle(i: usize, delta: i32, len: usize) -> usize {
    (i as i32 + delta).rem_euclid(len.max(1) as i32) as usize
}

/// EnumWindows returns Z order, which puts topmost windows ahead of the
/// last app used. Remember only handles, and only rank live switch candidates.
#[derive(Default)]
pub struct SwitchHistory {
    recent: Vec<HWND>,
    pending: Option<(HWND, HWND, f64)>,
}

impl SwitchHistory {
    fn remember(&mut self, hwnd: HWND) {
        if hwnd.is_invalid() || self.recent.first() == Some(&hwnd) { return; }
        self.recent.retain(|&h| h != hwnd);
        self.recent.truncate(31);
        self.recent.insert(0, hwnd);
    }

    pub fn activated(&mut self, from: HWND, to: HWND, now: f64) {
        self.remember(from);
        self.remember(to);
        // Another quick tap can arrive before the other thread finishes
        // activation. Only bridge that handoff, never override a third app.
        self.pending = (from != to).then_some((from, to, now + 0.25));
    }

    pub fn foreground(&mut self, hwnd: HWND, now: f64) -> HWND {
        if let Some((from, to, until)) = self.pending {
            if now < until && (hwnd == from || hwnd.is_invalid()) { return to; }
            self.pending = None;
        }
        self.remember(hwnd);
        hwnd
    }

    fn order(&mut self, windows: &mut [HWND]) {
        self.recent.retain(|h| windows.contains(h));
        windows.sort_by_key(|w| self.recent.iter().position(|h| h == w).unwrap_or(usize::MAX));
    }
}

fn initial_index(windows: &[HWND], origin: HWND, reverse: bool) -> usize {
    match windows.iter().position(|&w| w == origin) {
        Some(i) => cycle(i, if reverse { -1 } else { 1 }, windows.len()),
        None if reverse => windows.len().saturating_sub(1),
        None => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool { Back, Previous, Search, Next, Close }

struct Thumbnail {
    icon: Option<Image>,
    id: isize,
    source: HWND,
    title: String,
    bounds: RECT,
}
impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe {
            if self.id != 0 { let _ = DwmUnregisterThumbnail(self.id); }
        }
    }
}


// The live DWM thumbnails sit above the client surface. Native tooltips
// can wrap a full title without covering it with a mirrored window.
struct TitleTips {
    hwnd: HWND,
    text: Vec<Vec<u16>>,
}

impl Drop for TitleTips {
    fn drop(&mut self) {
        unsafe { let _ = DestroyWindow(self.hwnd); }
    }
}

impl TitleTips {
    fn new(owner: HWND, thumbs: &[Thumbnail], header: i32, dpi: u32) -> Result<Self> {
        use windows::Win32::UI::Controls::*;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, TOOLTIPS_CLASSW, None,
                WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX), 0,0,0,0, owner, None, None, None)?;
            let mut tips = Self { hwnd, text: Vec::new() };
            SendMessageW(hwnd, TTM_SETMAXTIPWIDTH, WPARAM(0), LPARAM((420 * dpi / 96) as isize));
            for (i, t) in thumbs.iter().enumerate() {
                let r = t.bounds;
                let rect = RECT { right: r.right - header, bottom: r.top + header, ..r };
                let mut text: Vec<u16> = t.title.encode_utf16().chain([0]).collect();
                let info = TTTOOLINFOW {
                    // This app also runs with comctl32 v5 (no v6 manifest).
                    cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                    uFlags: TTF_SUBCLASS | TTF_TRANSPARENT, hwnd: owner, rect, uId: i + 1,
                    lpszText: windows::core::PWSTR(text.as_mut_ptr()), ..Default::default()
                };
                if SendMessageW(hwnd, TTM_ADDTOOLW, WPARAM(0), LPARAM(&info as *const _ as isize)).0 != 0 {
                    tips.text.push(text);
                }
            }
            Ok(tips)
        }
    }
}

pub struct Preview {
    pub hwnd: HWND,
    pub bounds: RECT,
    thumbs: Vec<Thumbnail>,
    title_tips: Option<TitleTips>,
    sources: Vec<HWND>,
    unfiltered: Vec<HWND>,
    page: usize,
    columns: usize,
    capacity: usize,
    pad: i32,
    tile_w: i32,
    tile_h: i32,
    header: i32,
    hot: Option<(usize, bool)>,
    pressed: Option<(usize, bool, bool)>,
    pub tracking: bool,
    dwell_target: Option<usize>,
    switch: bool,
    chrome: Option<Box<Gfx>>,
    dpi: u32,
    accent: Color,
    surface: Surface,
    app_icon: Option<Image>,
    show_pending: bool,
    tool: Option<Tool>,
    searching: bool,
    filter: String,
    pointer: windows::Win32::Foundation::POINT,
    mark: [poni_core::spring::Spring; 2],
    rise: poni_core::spring::Spring,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.title_tips = None;
        self.thumbs.clear();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Preview {
    pub fn new(windows: &[HWND], anchor: RECT, work: RECT, edge: poni_core::settings::DockEdge, dpi: u32, previous: Option<Self>) -> Result<Option<Self>> {
        Self::make(windows, anchor, work, edge, dpi, false, previous)
    }

    pub fn theme(&mut self, surface: Surface, accent: Color) {
        self.surface = surface;
        self.accent = accent;
        unsafe { let _ = InvalidateRect(self.hwnd,None,false); }
    }

    pub fn prepare(&mut self, icon: Option<Image>, edge: poni_core::settings::DockEdge, from: Option<RECT>) {
        use poni_core::settings::DockEdge::*;
        self.app_icon = icon;
        self.show_pending = true;
        // Keep the live DWM image and the frame together. For a neighbouring
        // app, enter along the bar instead of popping up from the edge again.
        let lift = self.pad;
        let (dx,dy) = match (edge,from) {
            (Left | Right, Some(r)) => (0, r.top - self.bounds.top),
            (_, Some(r)) => (r.left - self.bounds.left, 0),
            (Left,None) => (-lift,0),
            (Right,None) => (lift,0),
            (Top,None) => (0,-lift),
            _ => (0,lift),
        };
        for (axis, offset) in self.mark.iter_mut().zip([dx,dy]) {
            axis.snap(offset.clamp(-8*lift,8*lift) as f32);
            axis.set_target(0.0);
        }
    }

    /// The dock's vblank clock drives only the entry. Once it lands the
    /// compositor keeps the video live without application frames.
    pub fn advance_dock(&mut self, dt: f32, animate: bool) -> bool {
        let before = self.mark.map(|a| a.value.round() as i32);
        let first = std::mem::take(&mut self.show_pending);
        if !first && before == [0,0] { return false; }
        for axis in &mut self.mark {
            if animate { axis.step(dt); } else { axis.snap(0.0); }
        }
        let offset = self.mark.map(|a| a.value.round() as i32);
        if first || before != offset {
            let mut flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
            if first && !cfg!(test) { flags |= SWP_SHOWWINDOW; }
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND::default(), self.bounds.left + offset[0],
                    self.bounds.top + offset[1], 0, 0, flags);
            }
        }
        offset != [0,0]
    }

    fn make(windows: &[HWND], anchor: RECT, work: RECT, edge: poni_core::settings::DockEdge, dpi: u32, switch: bool, previous: Option<Self>) -> Result<Option<Self>> {
        let valid: Vec<_> = windows
            .iter()
            .copied()
            .filter(|hwnd| unsafe { IsWindow(*hwnd).as_bool() })
            .collect();
        if valid.is_empty() {
            return Ok(None);
        }
        let scale = dpi as f32 / 96.0;
        let pad = (if switch { 14.0 } else { 8.0 } * scale).round() as i32;
        let header = (if switch { 38.0 } else { 36.0 } * scale).round() as i32;
        let mut tile_h = (if switch { 154.0 } else { 138.0 } * scale).round() as i32 + header;
        let mut max_width = (work.right - work.left) - 2 * pad;
        let mut max_height = work.bottom - work.top - pad;
        let gap = 2 * pad;
        use poni_core::settings::DockEdge::*;
        if switch {
            max_width = ((work.right - work.left) as f32 * 0.86) as i32 - 2 * pad;
            max_height = work.bottom - work.top - (96.0 * scale) as i32;
        } else {
            // Only use space on the inward side of the icon, including the pager.
            match edge {
                Auto | Bottom => max_height = anchor.top - gap - work.top - pad,
                Top => max_height = work.bottom - anchor.bottom - gap - pad,
                Left => max_width = work.right - anchor.right - gap - 2 * pad,
                Right => max_width = anchor.left - gap - work.left - 2 * pad,
            }
            // An anchor outside the usable area can occur during a monitor change.
            if max_width < header * 3 || max_height < header * 3 { return Ok(None); }
        }
        let target = (if switch { 276.0 } else { 248.0 } * scale).round() as i32;
        let columns = ((max_width / (target + pad)).clamp(1, 6) as usize).min(valid.len());
        if !switch {
            if valid.len().div_ceil(columns) > (max_height / (tile_h + pad)).max(1) as usize {
                max_height -= header;
            }
            tile_h = tile_h.min(max_height - pad);
        }
        let rows = valid.len().div_ceil(columns).min((max_height / (tile_h + pad)).max(1) as usize);
        let capacity = columns * rows;
        let tile_w = (max_width / columns as i32 - pad).clamp(20, target);
        let w = (tile_w + pad) * columns as i32 + pad;
        let h = (tile_h + pad) * rows as i32 + pad + if switch { header + pad / 2 } else if valid.len() > capacity { header } else { 0 };
        let (x, y) = match edge {
            Auto | Bottom => ((anchor.left + anchor.right - w) / 2, anchor.top - h - gap),
            Top => ((anchor.left + anchor.right - w) / 2, anchor.bottom + gap),
            Left => (anchor.right + gap, (anchor.top + anchor.bottom - h) / 2),
            Right => (anchor.left - w - gap, (anchor.top + anchor.bottom - h) / 2),
        };
        let (x,y) = if switch {
            ((work.left + work.right - w)/2, (work.top + work.bottom - h)/2)
        } else { (x,y) };
        let x = x.clamp(work.left, (work.right - w).max(work.left));
        let y = y.clamp(work.top, (work.bottom - h).max(work.top));
        let bounds = RECT { left:x, top:y, right:x+w, bottom:y+h };
        // Adjacent apps commonly have the same layout. Retain the HWND and
        // DirectWrite surface, replacing only the live sources on that page.
        if let Some(mut p) = previous.filter(|p| p.dpi == dpi && p.columns == columns && p.capacity == capacity
            && p.tile_w == tile_w && p.tile_h == tile_h && p.bounds.bottom - p.bounds.top == h) {
            p.bounds = bounds;
            p.sources = valid;
            p.page = 0;
            p.populate();
            return Ok(Some(p));
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if switch { WINDOW_EX_STYLE::default() } else { WS_EX_NOACTIVATE },
                CLASS,
                w!("Window previews"),
                WS_POPUP,
                x,
                y,
                w,
                h,
                None,
                None,
                GetModuleHandleW(None)?,
                None,
            )?
        };
        let mut preview = Self {
            hwnd,
            bounds,
            thumbs: Vec::new(), title_tips: None,
            sources: valid, unfiltered: Vec::new(), page: 0, columns, capacity, pad, tile_w, tile_h, header, hot: None, pressed: None,
            tracking: false, dwell_target: None, switch, filter: String::new(), pointer: Default::default(),
            chrome: None, dpi, accent: Color::hex(0x87CEFA), tool: None, searching: false,
            surface: Surface::default(), app_icon: None, show_pending: !switch,
            mark: [poni_core::spring::Spring::new(0.0, 1400.0, 75.0); 2],
            rise: poni_core::spring::Spring::new(0.0, 780.0, 56.0),
        };
        preview.populate();
        unsafe {
            let diameter = if switch { 4 * pad } else { 3 * pad };
            let round = CreateRoundRectRgn(0,0,w+1,h+1,diameter,diameter);
            if !round.is_invalid() && SetWindowRgn(hwnd,round,false) == 0 { let _ = DeleteObject(round); }
            if switch {
                let _ = GetCursorPos(&mut preview.pointer);
                preview.rise.snap((14.0 * scale).round());
                preview.rise.set_target(0.0);
            }
            let _ = InvalidateRect(hwnd,None,false);
        }
        Ok(Some(preview))
    }

    pub fn switcher(reverse: bool, accent: Color, origin: HWND, history: &mut SwitchHistory) -> Option<Self> {
        let monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Cursor);
        let mut wins = crate::dock_host::switch_windows();
        history.order(&mut wins);
        let mut p = Self::make(&wins, monitor.work, monitor.work, poni_core::settings::DockEdge::Bottom, monitor.dpi, true,None).ok()??;
        p.accent = accent;
        p.unfiltered = wins;
        p.focus(initial_index(&p.sources, origin, reverse), true);
        if !cfg!(test) {
            unsafe {
                let _ = SetWindowPos(p.hwnd, HWND_TOPMOST, p.bounds.left, p.bounds.top+p.rise.value as i32,0,0, SWP_NOSIZE | SWP_SHOWWINDOW);
                let _ = SetForegroundWindow(p.hwnd);
            }
        }
        Some(p)
    }

    fn focus(&mut self, index: usize, snap: bool) {
        if index >= self.sources.len() { return; }
        if self.page != index / self.capacity {
            self.page = index / self.capacity;
            self.populate();
        }
        let slot = index % self.capacity;
        let rect = self.thumbs[slot].bounds;
        self.hot = Some((slot,false));
        for (axis, pos) in self.mark.iter_mut().zip([rect.left, rect.top]) {
            if snap { axis.snap(pos as f32); } else { axis.set_target(pos as f32); }
        }
        unsafe { let _ = InvalidateRect(self.hwnd,None,false); }
    }

    pub fn advance_switch(&mut self, dt: f32, animate: bool) -> bool {
        let paint = self.mark.iter().any(|s| !s.is_settled());
        if self.rise.is_settled() && !paint { return false; }
        let previous = self.rise.value.round();
        for s in self.mark.iter_mut().chain([&mut self.rise]) {
            if animate { s.step(dt); } else { s.snap(s.target); }
        }
        unsafe {
            if previous != self.rise.value.round() {
                let _ = SetWindowPos(self.hwnd, HWND::default(), self.bounds.left, self.bounds.top+self.rise.value.round() as i32, 0, 0, SWP_NOACTIVATE|SWP_NOSIZE|SWP_NOZORDER);
            }
            if paint { let _ = InvalidateRect(self.hwnd, None, false); }
        }
        !self.rise.is_settled() || self.mark.iter().any(|s| !s.is_settled())
    }

    pub fn move_by(&mut self, delta: i32) {
        self.prune_closed();
        let Some((i,_)) = self.hot else { return };
        unsafe { let _ = GetCursorPos(&mut self.pointer); }
        self.focus(cycle(self.page * self.capacity + i, delta, self.sources.len()), false);
    }

    pub fn selected(&self) -> Option<HWND> {
        let hwnd = self.thumbs.get(self.hot?.0)?.source;
        unsafe { IsWindow(hwnd).as_bool().then_some(hwnd) }
    }

    fn tools(&self) -> [(Tool, Rect); 5] {
        let scale = self.dpi as f32 / 96.0;
        let width = (self.bounds.right - self.bounds.left) as f32 / scale;
        let y = (self.bounds.bottom - self.bounds.top) as f32 / scale - 33.0;
        let step = ((width - 24.0) / 5.0).min(42.0);
        let field = if self.searching || !self.filter.is_empty() {
            (width - 4.0 * step - 24.0).clamp(step, 236.0)
        } else { step };
        let mut x = (width - step * 4.0 - field) * 0.5;
        [Tool::Back, Tool::Previous, Tool::Search, Tool::Next, Tool::Close].map(|tool| {
            let w = if tool == Tool::Search { field } else { step };
            let r = Rect::new(x + 3.0, y - 17.0, w - 6.0, 34.0);
            x += w;
            (tool, r)
        })
    }

    /// Only a completed selection or a cancel ends the switcher.
    pub fn switch_point(&mut self, x: i32, y: i32, click: bool) -> Option<bool> {

        // Moving the popup generates mouse moves even if the user only touched the keyboard.
        let mut point = self.pointer;
        if unsafe { GetCursorPos(&mut point) }.is_ok() {
            // Small mouse movements during a keyboard chord must not replace
            // its selection. Measure from the last accepted move, not each event.
            let threshold = (self.dpi / 24).max(1);
            if !click && point.x.abs_diff(self.pointer.x).max(point.y.abs_diff(self.pointer.y)) < threshold { return None; }
            self.pointer = point;
        }
        let scale = self.dpi as f32 / 96.0;
        let point = Point::new(x as f32 / scale, y as f32 / scale);
        let tool = self.tools().into_iter().find(|(_,r)| r.contains(point)).map(|(tool,_)| tool);
        if tool != self.tool || (self.over_close() && self.hit(x,y).is_none()) {
            self.tool = tool;
            if let Some((i, _)) = self.hot { self.hot = Some((i, false)); }
            unsafe { let _ = InvalidateRect(self.hwnd, None, false); }
        }
        if let Some(tool) = tool {
            if click {
                match tool {
                    Tool::Back => return Some(false),
                    Tool::Previous => self.move_by(-1),
                    Tool::Next => self.move_by(1),
                    Tool::Close => self.close_selected(),
                    Tool::Search => {
                        self.searching = !self.searching;
                        if !self.filter.is_empty() {
                            self.filter.clear();
                            self.refilter();
                        }
                        unsafe { let _ = InvalidateRect(self.hwnd, None, false); }
                    }
                }
            }
            return None;
        }
        let (i,close) = self.hit(x,y)?;
        if self.hot != Some((i,close)) {
            self.focus(self.page*self.capacity+i, false);
            self.hot = Some((i,close));
        }
        if click {
            if !close { return Some(true); }
            self.close_selected();
        }
        None
    }

    fn over_close(&self) -> bool { self.hot.is_some_and(|(_,close)| close) }

    pub fn start_dwell(&mut self, at: Option<usize>) -> bool {
        let changed = at.is_none() || self.dwell_target != at;
        self.dwell_target = at;
        changed
    }

    pub fn cancel_dwell(&mut self) { self.dwell_target = None; }

    pub fn prune_closed(&mut self) {
        let alive = |h: &HWND| unsafe { IsWindow(*h).as_bool() };
        let count = self.unfiltered.len();
        self.unfiltered.retain(alive);
        if count == self.unfiltered.len() { return; }

        // Keep the focused window, or its nearest neighbour if it just closed.
        let index = self.page * self.capacity + self.hot.map_or(0, |(i, _)| i);
        let next = self.sources.iter().take(index).filter(|h| alive(h)).count();
        let visible = self.sources.len();
        self.sources.retain(alive);
        if visible == self.sources.len() { return; }
        let next = next.min(self.sources.len().saturating_sub(1));
        self.page = next / self.capacity;
        self.populate();
        self.focus(next, true);
    }

    pub fn close_selected(&mut self) {
        if let Some(hwnd) = self.selected() {
            // WM_CLOSE can be cancelled. Check once after dispatch even if
            // the dock (and therefore its shell event receiver) is disabled.
            unsafe {
                if PostMessageW(hwnd, WM_CLOSE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0)).is_ok() {
                    SetTimer(self.hwnd, 1, 120, None);
                }
            }
        }
    }

    pub fn type_filter(&mut self, code: u32) {
        match char::from_u32(code) {
            Some('\u{8}') => { self.filter.pop(); }
            Some(ch) if !ch.is_control() && self.filter.len() < 120 => self.filter.push(ch),
            _ => return,
        }
        self.searching = !self.filter.is_empty();
        self.refilter();
    }

    fn refilter(&mut self) {
        let q = self.filter.to_lowercase();
        self.sources = self.unfiltered.iter().copied().filter(|&w| {
            if !unsafe { IsWindow(w) }.as_bool() { return false; }
            let mut buf = [0u16; 512];
            let n = unsafe { GetWindowTextW(w,&mut buf) }.max(0) as usize;
            String::from_utf16_lossy(&buf[..n]).to_lowercase().contains(&q)
        }).collect();
        self.page = 0;
        self.populate();
        self.focus(0, true);
    }

    // Only the visible page holds DWM subscriptions. A protected source can
    // deny a thumbnail, but its title and activation target remain available.
    fn populate(&mut self) {
        self.title_tips = None;
        self.thumbs.clear();
        self.hot = None;
        self.pressed = None;
        let (pad, w, h) = (self.pad, self.tile_w, self.tile_h);
        for (i, &source) in self.sources.iter().skip(self.page*self.capacity).take(self.capacity).enumerate() {
            let row_len = (self.sources.len() - self.page*self.capacity - i/self.columns*self.columns).min(self.columns);
            let indent = if self.switch { (self.columns-row_len) as i32 * (w+pad) / 2 } else { 0 };
            let left = pad + indent + (i % self.columns) as i32 * (w + pad);
            let top = pad + (i / self.columns) as i32 * (h + pad);
            let bounds = RECT { left, top, right:left+w, bottom:top+h };
            let mut title = vec![0;512];
            let len = unsafe { GetWindowTextW(source,&mut title) }.max(0) as usize;
            title.truncate(len);
            if title.is_empty() { title = format!("Window {}", self.page*self.capacity+i+1).encode_utf16().collect(); }
            let icon = if self.switch {
                // Use the class icon without sending a blocking message to another process.
                [GCLP_HICONSM, GCLP_HICON].into_iter().find_map(|slot| {
                    let h = HICON(unsafe { GetClassLongPtrW(source, slot) } as *mut _);
                    if h.is_invalid() { None } else { crate::dock_host::image_from_icon(h) }
                })
            } else { None };
            let mut thumb = Thumbnail { id: 0, source, bounds, title: String::from_utf16_lossy(&title), icon };
            if let Ok(id) = unsafe { DwmRegisterThumbnail(self.hwnd,source) } {
                thumb.id = id;
                let inset = if self.switch { pad * 3 / 4 } else { pad };
                let mut dest = RECT { left: left+inset, top: top+self.header, right: bounds.right-inset, bottom: bounds.bottom-inset };
                if let Ok(size) = unsafe { DwmQueryThumbnailSourceSize(id) } {
                    if size.cx > 0 && size.cy > 0 {
                        let width = dest.right - dest.left;
                        let height = dest.bottom - dest.top;
                        let ratio = (width as f32/size.cx as f32).min(height as f32/size.cy as f32);
                        let fw = (size.cx as f32 * ratio).round() as i32;
                        let fh = (size.cy as f32 * ratio).round() as i32;
                        dest.left += (width-fw)/2;
                        dest.top += (height-fh)/2;
                        dest.right = dest.left+fw;
                        dest.bottom = dest.top+fh;
                    }
                }
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags:DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination:dest, opacity:255, fVisible:BOOL(1), ..Default::default()
                };
                if unsafe { DwmUpdateThumbnailProperties(id,&props) }.is_err() {
                    unsafe { let _ = DwmUnregisterThumbnail(id); }
                    thumb.id = 0;
                }
            }
            self.thumbs.push(thumb);
        }
        if !self.switch && !self.thumbs.is_empty() {
            self.title_tips = TitleTips::new(self.hwnd, &self.thumbs, self.header, self.dpi).ok();
        }
        unsafe { let _ = InvalidateRect(self.hwnd,None,false); }
    }

    pub fn scroll(&mut self, next: bool) {
        let pages = self.sources.len().div_ceil(self.capacity);
        if pages < 2 { return; }
        self.page = if next { (self.page+1)%pages } else { (self.page+pages-1)%pages };
        self.populate();
    }

    fn hit(&self, x:i32, y:i32) -> Option<(usize,bool)> {
        self.thumbs.iter().enumerate().find_map(|(i,t)| {
            let r=t.bounds;
            (x>=r.left && x<r.right && y>=r.top && y<r.bottom)
                .then_some((i, x>=r.right-self.header && y<r.top+self.header))
        })
    }

    pub fn point(&mut self, x:i32,y:i32) -> Option<RECT> {
        let hot = self.hit(x,y);
        if self.hot == hot { return None; }
        let dirty = match (self.hot, hot) {
            (Some((a,_)), Some((b,_))) if a == b => {
                let r = self.thumbs[a].bounds;
                RECT { left:r.right-self.header, top:r.top, right:r.right, bottom:r.top+self.header }
            }
            (Some((i,_)), None) | (None, Some((i,_))) => self.thumbs[i].bounds,
            _ => RECT { left:0, top:0, right:self.bounds.right-self.bounds.left, bottom:self.bounds.bottom-self.bounds.top },
        };
        self.hot=hot;
        unsafe { let _=InvalidateRect(self.hwnd,Some(&dirty),false); }
        Some(dirty)
    }

    fn draw_preview(&mut self, dirty: Option<RECT>) -> Result<()> {
        let tools = self.tools();
        let w = self.bounds.right - self.bounds.left;
        let h = self.bounds.bottom - self.bounds.top;
        // A quick Alt+Tab can finish before WM_PAINT. Only allocate a surface when visible.
        if self.chrome.is_none() {
            let mut gfx = Gfx::new(self.dpi as f32, self.hwnd)?.software_only();
            gfx.set_surface(w, h)?;
            self.chrome = Some(Box::new(gfx));
        }
        let gfx = self.chrome.as_mut().unwrap();
        if !self.switch { gfx.set_look(self.surface.look()); }
        let s = gfx.scale();
        let b = Rect::new(0.0, 0.0, w as f32 / s, h as f32 / s);
        let area = dirty.unwrap_or(RECT { left: 0, top: 0, right: w, bottom: h });
        let mut c = gfx.begin(area)?;
        if !self.switch {
            let head = self.header as f32 / s;
            let style = TextStyle::new(13.0).weight(Weight::Semibold).color(Color::white(0.96));
            let accent = self.accent;
            let group = self.sources.len() > 1;
            c.fill_rect(b, self.surface.background(accent));
            c.stroke_rrect(b.inset(0.5,0.5), 11.5, self.surface.border(), 1.0);
            for (i, t) in self.thumbs.iter().enumerate() {
                if t.bounds.right <= area.left || t.bounds.left >= area.right || t.bounds.bottom <= area.top || t.bounds.top >= area.bottom { continue; }
                let r = Rect::new(t.bounds.left as f32 / s, t.bounds.top as f32 / s, self.tile_w as f32 / s, self.tile_h as f32 / s);
                let hot = self.hot.is_some_and(|(slot, _)| slot == i);
                if group || hot {
                    c.fill_rrect(r, 9.0, if hot { accent.with_alpha(0.10) } else { Color::white(0.045) });
                    c.stroke_rrect(r.inset(0.5,0.5), 8.5, if hot { accent.with_alpha(0.64) } else { Color::white(0.09) }, 1.0);
                }
                let center = r.y + head * 0.5;
                let icon = Rect::new(r.x+9.0,center-9.0,18.0,18.0);
                if let Some(img) = &self.app_icon { c.image(img, icon, 3.0); }
                else { c.icon(Icon::AppWindow, icon, accent); }
                c.text(&t.title, Rect::new(r.x+35.0, r.y, r.w-head-37.0, head), &style);
                let close = Point::new(r.right() - head * 0.5, center);
                let danger = self.hot == Some((i,true));
                c.fill_circle(close, 11.0, if danger { Color::hex(0xBD3346) } else { Color::white(if hot { 0.13 } else { 0.07 }) });
                let glyph = if danger && self.surface.look().light { Color::black(1.0) } else { Color::white(0.90) };
                let size = if danger && self.pressed == Some((i,true,false)) { 11.0 } else { 14.0 };
                c.icon(Icon::Close, Rect::from_center(close, size, size), glyph);
                let well = Rect::new(r.x+5.0,r.y+head-2.0,r.w-10.0,r.h-head-3.0);
                c.fill_rrect(well, 6.0, Color::white(0.05));
                if t.id == 0 {
                    let placeholder = Rect::from_center(well.center(), 32.0, 32.0);
                    if let Some(img) = &self.app_icon { c.image(img, placeholder, 5.0); }
                    else { c.icon(Icon::AppWindow, placeholder, Color::white(0.5)); }
                }
            }
            if self.sources.len() > self.capacity {
                let label = format!("‹     {} / {}    ·    Cuộn để xem thêm     ›", self.page + 1, self.sources.len().div_ceil(self.capacity));
                c.text(&label, Rect::new(0.0, b.h - head, b.w, head), &style.center());
            }
            drop(c);
            return gfx.end();
        }
        let accent = self.accent;
        let base = Color::lerp(Color::hex(0x14151A), accent, 0.048);
        c.fill_rect(b, base);
        c.stroke_rrect(b.inset(0.6, 0.6), 27.0, Color::white(0.18), 1.2);
        if self.hot.is_some() {
            let mark = Rect::new(self.mark[0].value / s, self.mark[1].value / s, self.tile_w as f32 / s, self.tile_h as f32 / s);
            c.fill_rrect(mark.inset(-5.0, -5.0), 21.0, accent.with_alpha(0.10));
            c.stroke_rrect(mark.inset(-3.0, -3.0), 19.0, Color::lerp(accent, Color::white(1.0), 0.22), 3.0);
        }
        for (i, t) in self.thumbs.iter().enumerate() {
            let hot = self.hot.is_some_and(|(slot,_)| slot == i);
            let r = Rect::new(t.bounds.left as f32 / s, t.bounds.top as f32 / s, self.tile_w as f32 / s, self.tile_h as f32 / s);
            let card = Color::lerp(base, if hot { accent } else { Color::white(1.0) }, if hot { 0.23 } else { 0.068 });
            c.fill_rrect(r, 16.0, card);
            c.stroke_rrect(r.inset(0.5, 0.5), 15.5, Color::white(0.08), 1.0);
            let head = self.header as f32 / s;
            let icon = Rect::new(r.x + 13.0, r.y + (head - 17.0) * 0.5, 17.0, 17.0);
            if let Some(img) = &t.icon { c.image(img, icon, 3.0); }
            else { c.icon(Icon::AppWindow, icon, if hot { accent } else { Color::white(0.62) }); }
            let title = Rect::new(r.x + 38.0, r.y, (r.w - 78.0).max(0.0), head);
            c.text(&t.title, title, &TextStyle::new(13.0).weight(Weight::Semibold)
                .color(Color::white(if hot { 1.0 } else { 0.8 })));
            let close = Point::new(r.right() - head * 0.5, r.y + head * 0.5);
            let danger = self.hot == Some((i,true));
            if hot { c.fill_circle(close, 12.5, if danger { Color::hex(0xBD3346) } else { Color::white(0.14) }); }
            let size = if danger { 18.0 } else { 16.0 };
            c.icon(Icon::Close, Rect::from_center(close, size, size), Color::white(if hot { 1.0 } else { 0.75 }));
            let well = Rect::new(r.x + 7.0, r.y + head - 3.0, r.w - 14.0, r.h - head - 4.0);
            c.fill_rrect(well, 10.0, Color::black(0.29));
        }
        if self.thumbs.is_empty() {
            let p = Point::new(b.center().x, b.center().y - 28.0);
            c.icon(Icon::Search, Rect::from_center(p, 32.0, 32.0), Color::white(0.38));
        }
        for (tool, r) in tools {
            let active = self.tool == Some(tool);
            let field = tool == Tool::Search && (self.searching || !self.filter.is_empty());
            let color = if tool == Tool::Close { Color::hex(0xFF97A5) } else if active || field { accent } else { Color::white(0.83) };
            c.fill_rrect(r, 17.0, color.with_alpha(if active { 0.20 } else if field { 0.13 } else { 0.07 }));
            let p = r.center();
            if matches!(tool, Tool::Next | Tool::Previous) {
                let d = if tool == Tool::Next { 1.0 } else { -1.0 };
                for dy in [-4.5, 4.5] {
                    c.line(Point::new(p.x - 2.0 * d, p.y + dy), Point::new(p.x + 2.5 * d, p.y), color, 1.8);
                }
            } else {
                let icon = match tool { Tool::Search => Icon::Search, Tool::Close => Icon::Close, _ => Icon::Undo };
                let center = if field { Point::new(r.x + 17.0, p.y) } else { p };
                c.icon(icon, Rect::from_center(center, 18.0, 18.0), color);
                if field {
                    c.stroke_rrect(r.inset(0.5, 0.5), 16.5, accent.with_alpha(0.56), 1.0);
                    if self.filter.is_empty() {
                        c.line(Point::new(r.x + 33.0, p.y - 7.0), Point::new(r.x + 33.0, p.y + 7.0), color, 1.5);
                    } else {
                        c.text(&self.filter, Rect::new(r.x + 32.0, r.y, (r.w - 42.0).max(0.0), r.h), &TextStyle::new(13.0));
                    }
                }
            }
        }
        drop(c);
        gfx.end()
    }

    pub fn paint(&mut self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd,&mut ps);
            if self.draw_preview(Some(ps.rcPaint)).is_ok() {
                let _ = self.chrome.as_ref().unwrap().blit(dc, ps.rcPaint);
                let _ = EndPaint(self.hwnd, &ps);
                return;
            }
            let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
            let fill = |r:RECT, color| {
                SetDCBrushColor(dc,COLORREF(color));
                FillRect(dc,&r,brush);
            };
            fill(ps.rcPaint,0x221C1B);
            let font = CreateFontW(-(self.dpi as i32*13/96),0,0,0,500,0,0,0,1,0,0,5,0,w!("Segoe UI"));
            let old = SelectObject(dc,font);
            SetBkMode(dc,TRANSPARENT);
            SetTextColor(dc,COLORREF(0xFAF7F6));
            let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
            for (i,t) in self.thumbs.iter_mut().enumerate() {
                let r = t.bounds;
                let hot = self.hot.is_some_and(|(j,_)|j==i);
                fill(r,if hot {0x473936} else {0x2E2826});
                let mut title = RECT {left:r.left+self.pad, top:r.top, right:r.right-self.header, bottom:r.top+self.header};
                DrawTextW(dc,&mut t.title.encode_utf16().collect::<Vec<_>>(),&mut title,flags);
                let mut close = RECT { left:r.right-self.header, right:r.right, ..title };
                if self.hot==Some((i,true)) { fill(close,0x4943C3); }
                DrawTextW(dc,&mut ['×' as u16], &mut close,flags|DT_CENTER);
            }
            if !self.switch && self.sources.len()>self.capacity {
                let h=self.bounds.bottom-self.bounds.top;
                let mut r=RECT {left:0,top:h-self.header,right:self.bounds.right-self.bounds.left,bottom:h};
                let mut label:Vec<_>=format!("‹     {} / {}    ·    Cuộn để xem thêm     ›",self.page+1,self.sources.len().div_ceil(self.capacity)).encode_utf16().collect();
                DrawTextW(dc,&mut label,&mut r,flags|DT_CENTER);
            }
            SelectObject(dc,old);
            let _=DeleteObject(font);
            let _=EndPaint(self.hwnd,&ps);
        }
    }

    pub fn press(&mut self, x:i32, y:i32, middle:bool) {
        self.point(x,y);
        self.pressed = self.hot.map(|(i,cross)| (i,cross,middle));
        if let Some((i,true,false)) = self.pressed {
            unsafe { let _ = InvalidateRect(self.hwnd,Some(&self.thumbs[i].bounds),false); }
        }
    }

    pub fn cancel_press(&mut self) {
        if let Some((i,true,false)) = self.pressed.take() {
            unsafe { let _ = InvalidateRect(self.hwnd,Some(&self.thumbs[i].bounds),false); }
        }
    }

    pub fn select(&mut self, x:i32, y:i32, middle:bool) -> bool {
        let pressed = self.pressed;
        self.cancel_press();
        let Some((i, cross)) = self.hit(x,y) else {
            if self.sources.len()>self.capacity && y>=self.bounds.bottom-self.bounds.top-self.header {
                self.scroll(x>=(self.bounds.right-self.bounds.left)/2);
            }
            return false;
        };
        if pressed != Some((i,cross,middle)) { return false; }
        let target = self.thumbs[i].source;
        unsafe {
            if !IsWindow(target).as_bool() { return true; }
            if middle || cross {
                let _=PostMessageW(target,WM_CLOSE,windows::Win32::Foundation::WPARAM(0),windows::Win32::Foundation::LPARAM(0));
            } else {
                if IsIconic(target).as_bool() { let _=ShowWindow(target,SW_RESTORE); }
                let _=SetForegroundWindow(target);
            }
        }
        true
    }
}
