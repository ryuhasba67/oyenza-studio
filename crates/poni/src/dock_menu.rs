//! Focusable, DPI-aware dock flyout. Exists only while a menu is open.
use super::*;
use crate::dock_glass::{Glass, Surface};
use crate::dock_jump::JumpAction;
use dock_context::{Command, Commands};
use poni_core::geom::palette;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

#[path = "dock_launcher.rs"]
mod launcher;

#[derive(Clone)]
enum Choice {
    Tool(launcher::Tool),
    Tile(dock_start::Tile),
    Native,
    Apps,
    RestoreStartPins,
    Recycle,
    EmptyBin,
    WindowsOptions,
    Windows(Command),
    Account,
    Downloads,
    Power,
    Disabled,
    Back,
    EditFolder,
    FolderIcon,
    Pin,
    Open,
    Close,
    End,
    Jump(JumpAction),
    Settings,
    Manager,
    Restore,
    Quit,
    Desktop,
}
const MENU_ROW_H: f32 = 35.0;

struct Row {
    rect: Rect,
    icon: Icon,
    label: String,
    choice: Choice,
    divider: bool,
}

impl Row {
    fn shortcut(&self) -> &'static str {
        use launcher::Tool;
        match self.choice {
            Choice::Manager | Choice::Tool(Tool::Program("taskmgr.exe")) => "Ctrl+Shift+Esc",
            Choice::Desktop | Choice::Tool(Tool::Key(b'D')) => "Win+D",
            Choice::Tool(Tool::Key(b'E')) => "Win+E",
            Choice::Tool(Tool::Key(b'S')) => "Win+S",
            Choice::Tool(Tool::Key(b'R')) => "Win+R",
            Choice::Tool(Tool::Settings("")) => "Win+I",
            Choice::Windows(Command::Back) => "Esc",
            _ => "",
        }
    }

    fn warning(&self) -> bool {
        match self.choice {
            Choice::Close | Choice::End | Choice::Quit | Choice::EmptyBin | Choice::Restore => true,
            Choice::Tool(launcher::Tool::Power("/s" | "/r" | "/l")) => true,
            Choice::Pin | Choice::Windows(_) => matches!(self.icon, Icon::Trash | Icon::Minus | Icon::PinFill),
            _ => false,
        }
    }
}

struct Popup {
    behind: Vec<Row>,
    rect: Rect,
    origin: usize,
}

pub(crate) struct Menu {
    owners: Vec<(HWND, u32)>,
    pub hwnd: HWND,
    gfx: Gfx,
    at: (i32, i32),
    scale: f32,
    bounds: Rect,
    frame: (i32, i32, i32),
    vertical_anchor: Option<VerticalAnchor>,
    edge: DockEdge,
    rows: Vec<Row>,
    item: Option<Item>,
    selected: Option<usize>,
    confirm: bool,
    accent: Color,
    season: Season,
    surface: Surface,
    opacity: u32,
    glass: Option<Glass>,
    pub child: Option<Box<Menu>>,
    commands: Option<Box<Commands>>,
    start: Option<launcher::Start>,
    scroll: f32,
    scroll_to: Option<f32>,
    content: f32,
    popup: Option<Popup>,
    opening: f32,
    closing: bool,
    heat: f32,
    from: Option<Rect>,
    last_frame: Option<f64>,
    speed: f32,
    pub tracking: bool,
}
fn highlight(from: Option<Rect>, to: Rect, t: f32) -> Rect {
    let Some(a) = from else { return to };
    let mix = |x: f32, y: f32| x + (y-x) * t;
    Rect::new(mix(a.x,to.x), mix(a.y,to.y), mix(a.w,to.w), mix(a.h,to.h))
}

impl Drop for Menu {
    fn drop(&mut self) {
        self.child = None;
        self.glass = None;
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

// Keep the original screen coordinate even if a tall menu hit a monitor edge.
// The shorter power menu and the loaded launcher can then center independently.
struct VerticalAnchor {
    center: i32,
    top: i32,
    bottom: i32,
}

fn placement(d: &DockWindow, anchor: Option<poni_core::geom::Point>, width: f32, height: f32) -> ((i32, i32), i32, i32, Option<VerticalAnchor>) {
    let s = d.scale();
    let card = d.card();
    let gap = (8.0 * s).ceil() as i32;
    let mut area = d.monitor.rect;
    match d.edge {
        DockEdge::Top => area.top = d.at.1 + (card.bottom() * s).ceil() as i32 + gap,
        DockEdge::Left => area.left = d.at.0 + (card.right() * s).ceil() as i32 + gap,
        DockEdge::Right => area.right = d.at.0 + (card.x * s).floor() as i32 - gap,
        _ => area.bottom = d.at.1 + (card.y * s).floor() as i32 - gap,
    }
    let w = ((width * s).ceil() as i32).min(area.right - area.left).max(1);
    let h = ((height * s).ceil() as i32).min(area.bottom - area.top).max(1);
    let mut cursor = POINT::default();
    if let Some(p) = anchor {
        cursor.x = d.at.0 + (p.x * s) as i32;
        cursor.y = d.at.1 + (p.y * s) as i32;
    } else {
        unsafe {
            let _ = GetCursorPos(&mut cursor);
        }
    }
    let mut x = (cursor.x - w / 2).clamp(area.left, (area.right - w).max(area.left));
    let mut y = (cursor.y - h / 2).clamp(area.top, (area.bottom - h).max(area.top));
    match d.edge {
        DockEdge::Top => y = area.top,
        DockEdge::Left => x = area.left,
        DockEdge::Right => x = area.right - w,
        _ => y = area.bottom - h,
    }
    let vertical = d.vertical().then_some(VerticalAnchor { center: cursor.y, top: area.top, bottom: area.bottom });
    ((x, y), w, h, vertical)
}

fn can_end(path: &str) -> bool {
    let name = name_of(path);
    !name.is_empty()
        && !["explorer", "applicationframehost", "shellexperiencehost"]
            .iter()
            .any(|n| name.eq_ignore_ascii_case(n))
}

impl Menu {
    pub fn owns(&self, hwnd: HWND) -> bool {
        self.hwnd == hwnd || self.child.as_ref().is_some_and(|child| child.hwnd == hwnd)
    }

    pub(super) fn refresh_effects(&mut self) {
        if let Some(glass) = &mut self.glass {
            glass.refresh_effects();
        }
        if let Some(child) = &mut self.child {
            child.refresh_effects();
        }
    }

    pub(super) fn update_theme(&mut self, accent: Color, season: Season, surface: Surface, dock: Option<&Glass>) {
        self.accent = accent;
        self.season = season;
        self.surface = surface;
        if !surface.glass() {
            self.glass = None;
        } else if self.glass.is_none() {
            self.glass = dock.and_then(|g| g.flyout().ok());
        }
        let _ = self.paint();
        if let Some(child) = &mut self.child {
            child.update_theme(accent, season, surface, dock);
        }
    }

    pub fn is_bin(&self) -> bool {
        matches!(self.rows.first().map(|row| &row.choice), Some(Choice::Recycle))
    }
    pub(super) fn bin_changed(&mut self, full: Option<bool>) {
        if self.is_bin() {
            self.rows[1].choice = if full == Some(false) { Choice::Disabled } else { Choice::EmptyBin };
            let _ = self.paint();
        }
    }
    pub(super) fn new(d: &DockWindow, index: Option<usize>) -> Result<Self> {
        let item = index.and_then(|i| d.items.get(i)).filter(|a| a.button == Button::App).cloned();
        let scale = d.scale();
        let screen = d.monitor.rect;
        let width = 268.0_f32.min((screen.right - screen.left) as f32 / scale);
        let mut rows = Vec::new();
        let mut y = 7.0;
        let mut add = |label: &str, icon, choice, divider| {
            if divider {
                y += 9.0;
            }
            rows.push(Row {
                rect: Rect::new(6.0, y, width - 12.0, MENU_ROW_H),
                icon,
                label: label.to_owned(),
                choice,
                divider,
            });
            y += MENU_ROW_H;
        };
        if index.is_some_and(|i| d.items.get(i).is_some_and(|it| it.button == Button::Start)) {
            launcher::win_x(&mut add);
        } else if index.is_some_and(|i| d.items.get(i).is_some_and(|it| it.button == Button::Trash)) {
            add("Open Recycle Bin", Icon::Folder, Choice::Recycle, false);
            add(
                "Empty Recycle Bin",
                Icon::Trash,
                if d.bin_full == Some(false) {
                    Choice::Disabled
                } else {
                    Choice::EmptyBin
                },
                true,
            );
        } else if let Some(app) = &item {
            app_rows(&mut add, app);
            add("Windows options…", Icon::Windows, Choice::WindowsOptions, false);
            let docs = crate::dock_jump::load_for_group((!app.app_id.is_empty()).then_some(app.app_id.as_str()), &app.exe, Some(&app.path));
            let max = (((screen.bottom - screen.top) as f32 / scale - 310.0) / 35.0).clamp(0.0, 6.0) as usize;
            for (n, jump) in docs
                .sections
                .into_iter()
                .flat_map(|s| s.items)
                .filter(|j| !j.label.eq_ignore_ascii_case("New window") && !j.label.eq_ignore_ascii_case("Open new window"))
                .take(max)
                .enumerate()
            {
                add(&jump.label, Icon::Open, Choice::Jump(jump.action), n == 0);
            }
            if !app.windows.is_empty() {
                add(
                    if app.windows.len() > 1 {
                        "Close all windows"
                    } else {
                        "Close window"
                    },
                    Icon::Close,
                    Choice::Close,
                    true,
                );
                if can_end(&app.exe) {
                    add("End task", Icon::Stop, Choice::End, false);
                }
            }
        } else {
            add("Taskbar settings", Icon::Sliders, Choice::Settings, false);
            add("Task Manager", Icon::Gauge, Choice::Manager, false);
            add("Show desktop", Icon::Screen, Choice::Desktop, false);
            add("Restore Windows taskbar", Icon::Windows, Choice::Restore, true);
            add("Quit Oyenza Studio", Icon::Close, Choice::Quit, false);
        }
        Self::create(d, index, width, y + 7.0, rows, item, None, None)
    }

    fn create(
        d: &DockWindow,
        index: Option<usize>,
        width: f32,
        height: f32,
        rows: Vec<Row>,
        item: Option<Item>,
        start: Option<launcher::Start>,
        commands: Option<Box<Commands>>,
    ) -> Result<Self> {
        let scale = d.scale();
        let child = commands.is_some();
        let (at, w, h, vertical_anchor) = if let Some(cmd) = &commands {
            let screen = d.monitor.rect;
            let p = cmd.request.point;
            let w = ((width * scale).ceil() as i32).min(screen.right - screen.left);
            let h = ((height * scale).ceil() as i32).min(screen.bottom - screen.top);
            let offset = (5.0 * scale) as i32;
            let x = if p.x + offset + w <= screen.right {
                p.x + offset
            } else {
                p.x - w - offset
            };
            (
                (
                    x.clamp(screen.left, screen.right - w),
                    (p.y - (21.0 * scale) as i32).clamp(screen.top, screen.bottom - h),
                ),
                w,
                h,
                None,
            )
        } else {
            // Only the launcher spans the dock. Win+X belongs to the clicked tile.
            let anchor = if start.is_some() {
                Some(d.card().center())
            } else {
                index.filter(|&i| i < d.items.len()).map(|i| d.tile(i).center())
            };
            placement(d, anchor, width, height)
        };
        let bounds = Rect::new(0.0, 0.0, w as f32 / scale, h as f32 / scale);
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | if child { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE::default() },
                CLASS,
                w!("Oyenza taskbar menu"),
                WS_POPUP,
                at.0,
                at.1,
                w,
                h,
                commands.as_ref().map_or(d.hwnd, |c| c.request.owner),
                None,
                GetModuleHandleW(None)?,
                None,
            )?;
            let gfx = match Gfx::new(d.dpi as f32, hwnd) {
                Ok(gfx) => gfx.software_only(),
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            let owners = item
                .iter()
                .flat_map(|app| &app.windows)
                .map(|&window| {
                    let mut pid = 0;
                    GetWindowThreadProcessId(window, Some(&mut pid));
                    (window, pid)
                })
                .collect();
            let mut menu = Self {
                opening: if start.is_some() { 0.0 } else { 1.0 },
                closing: false,
                heat: 1.0,
                from: None,
                popup: None,
                tracking: false,
                last_frame: None,
                speed: match d.options.speed {
                    DockSpeed::Slow => 0.76,
                    DockSpeed::Normal => 1.0,
                    DockSpeed::Fast => 1.38,
                },
                start,
                scroll: 0.0,
                scroll_to: None,
                content: height,
                owners,
                hwnd,
                gfx,
                at,
                scale,
                bounds,
                frame: (at.1, w, h),
                vertical_anchor,
                edge: d.edge,
                rows,
                item,
                selected: None,
                confirm: false,
                accent: d.accent,
                season: d.season,
                surface: d.surface,
                glass: d.glass.as_ref().filter(|_| d.surface.glass()).and_then(|g| g.flyout().ok()),
                opacity: d.options.opacity,
                commands,
                child: None,
            };
            menu.rebuild();
            menu.fit()?;
            menu.paint()?;
            if !cfg!(test) {
                if child {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            Ok(menu)
        }
    }
    // Preserve the edge facing the taskbar when a folder or submenu shrinks.
    fn fit(&mut self) -> Result<()> {
        let (top, w, max_h) = self.frame;
        let height = if self.is_start() { self.content.max(380.0) } else { self.content };
        let h = ((height * self.scale).ceil() as i32).clamp(1, max_h);
        self.at.1 = if let Some(anchor) = &self.vertical_anchor {
            (anchor.center - h / 2).clamp(anchor.top, anchor.bottom - h)
        } else if matches!(self.edge, DockEdge::Bottom | DockEdge::Auto) {
            top + max_h - h
        } else {
            top
        };
        self.bounds.h = h as f32 / self.scale;
        self.scroll = self.scroll.min((self.content - self.bounds.h).max(0.0));
        self.add_footer();
        self.gfx.set_surface(w, h)
    }

    #[cfg(test)]
    pub(super) fn check_glass(&self, enabled: bool, light: bool) {
        assert_eq!(self.glass.is_some(), enabled);
        assert_eq!(self.gfx.look().light, light);
        if let Some(child) = &self.child {
            child.check_glass(enabled, light);
        }
    }
    #[cfg(test)]
    pub(super) fn check_scroll(&mut self) {
        let dt = 1.0 / 144.0;
        self.scroll(-60);
        self.scroll(-60);
        let target = self.scroll_to.unwrap();
        assert!(self.advance(true, 0.6, dt));
        assert!(self.scroll > 0.0 && self.scroll < target);
        for i in 1..100 {
            if !self.advance(true, 0.6 + i as f64 * dt, dt) { break; }
        }
        assert_eq!(self.scroll, target);
        assert!(self.scroll_to.is_none());
        self.scroll(-1200);
        self.advance(false, 2.0, dt);
        assert_eq!(self.scroll, self.content - self.bounds.h);
        self.scroll(1200);
        self.advance(false, 2.1, dt);
        assert_eq!(self.scroll, 0.0);
    }

    #[cfg(test)]
    pub(super) fn check_hover(&mut self) {
        let Some(i) = self.rows.iter().position(|r| matches!(r.choice, Choice::Tile(_))) else {
            return;
        };
        self.focus_row(i);
        let area = RECT {
            left: 0,
            top: 0,
            right: (self.bounds.w * self.scale).round() as i32,
            bottom: (self.bounds.h * self.scale).round() as i32,
        };
        self.gfx.request_capture(area);
        self.advance(false, 0.0, 1.0 / 60.0);
        let partial = self.gfx.take_capture();
        self.gfx.request_capture(area);
        self.paint().unwrap();
        let complete = self.gfx.take_capture();
        assert_eq!(partial.len(), complete.len());
        assert!(partial.iter().zip(complete).filter(|(a, b)| a.abs_diff(*b) > 2).count() < 32);
    }
    #[cfg(test)]
    pub(super) fn check_row_hits(&mut self) {
        let scroll = self.scroll;
        for i in 0..self.rows.len() {
            self.focus_row(i);
            let p = self.rows[i].rect.center();
            let y = p.y - self.scroll;
            assert!(y > 0.0 && y < self.bounds.h, "offscreen: {}", self.rows[i].label);
            self.point(-1, -1);
            self.point((p.x * self.scale).round() as i32, (y * self.scale).round() as i32);
            assert_eq!(self.selected, Some(i), "wrong hit for {}", self.rows[i].label);
            assert!(!self.rows[i].label.is_empty());
        }
        self.scroll = scroll;
        self.select(None);
    }

    #[cfg(test)]
    pub(super) fn check_start_pins(&mut self, count: usize, restore: bool) {
        let shown = self.rows.iter().filter(|r| !r.divider).map(|row| match &row.choice {
            Choice::Tile(t) => t.children.len().max(1),
            _ => 0,
        }).sum::<usize>();
        assert_eq!(shown, count);
        let button = self.rows.iter().position(|r| matches!(r.choice, Choice::RestoreStartPins));
        assert_eq!(button.is_some(), restore);
        if let Some(i) = button {
            self.focus_row(i);
            let p = self.rows[i].rect.center();
            self.point((p.x * self.scale) as i32, ((p.y - self.scroll) * self.scale) as i32);
            assert_eq!(self.selected, button);
        }
    }
    #[cfg(test)]
    pub(super) fn select_recommended(&mut self) -> bool {
        let Some(i) = self.rows.iter().rposition(|r| r.divider && matches!(r.choice, Choice::Tile(_))) else {
            return false;
        };
        self.focus_row(i);
        let r = self.rows[i].rect;
        self.point(
            (r.center().x * self.scale) as i32,
            ((r.center().y - self.scroll) * self.scale) as i32,
        );
        assert_eq!(self.selected, Some(i));
        true
    }
    #[cfg(test)]
    pub(super) fn check_bin(&self, full: bool) {
        assert!(matches!(self.rows[0].choice, Choice::Recycle));
        assert!(matches!(
            (&self.rows[1].choice, full),
            (Choice::EmptyBin, true) | (Choice::Disabled, false)
        ));
    }
    #[cfg(test)]
    pub(super) fn check_power_placement(&mut self, d: &DockWindow) {
        let power = self.rows.iter().position(|r| matches!(r.choice, Choice::Tool(launcher::Tool::PowerMenu))).unwrap();
        assert!(self.navigate(power));
        self.check_placement(d);
        assert!(self.navigate(0)); // Back
        self.check_placement(d);
    }
    #[cfg(test)]
    pub(super) fn check_placement(&mut self, d: &DockWindow) {
        let card = d.card();
        let s = d.scale();
        let (x, y) = self.at;
        let right = x + (self.bounds.w * s).round() as i32;
        let bottom = y + (self.bounds.h * s).round() as i32;
        assert!(x >= d.monitor.rect.left && y >= d.monitor.rect.top && right <= d.monitor.rect.right && bottom <= d.monitor.rect.bottom);
        // Called for the launcher and the menu on the Start button, including
        // the cases where a tall menu has to be clamped to the screen.
        let anchor = if self.is_start() {
            card.center()
        } else {
            d.tile(d.start_index().unwrap()).center()
        };
        if d.vertical() {
            let h = bottom - y;
            let expected = (d.at.1 + (anchor.y * s) as i32 - h / 2).clamp(d.monitor.rect.top, d.monitor.rect.bottom - h);
            assert_eq!(y, expected);
        } else {
            let w = right - x;
            let expected = (d.at.0 + (anchor.x * s) as i32 - w / 2).clamp(d.monitor.rect.left, d.monitor.rect.right - w);
            assert_eq!(x, expected);
        }
        assert!(match d.edge {
            DockEdge::Left => x > d.at.0 + (card.right() * s) as i32,
            DockEdge::Right => right < d.at.0 + (card.x * s) as i32,
            DockEdge::Top => y > d.at.1 + (card.bottom() * s) as i32,
            _ => bottom < d.at.1 + (card.y * s) as i32,
        });
    }
    #[cfg(test)]
    pub(super) fn captured_look(&self) -> &'static poni_core::look::Look { self.gfx.look() }

    #[cfg(test)]
    pub(super) fn capture(&mut self, file: &str) {
        let width = (self.bounds.w * self.scale).ceil() as i32;
        let height = (self.bounds.h * self.scale).ceil() as i32;
        self.gfx.request_capture(RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        });
        self.paint().unwrap();
        super::tests::save(file, self.gfx.take_capture(), width, height);
    }

    fn paint(&mut self) -> Result<()> {
        self.paint_region(None)
    }

    fn paint_region(&mut self, region: Option<Rect>) -> Result<()> {
        let b = self.bounds;
        let color = self.accent;
        self.gfx.set_look(self.surface.look());
        {
            let r = region.unwrap_or(b);
            let s = self.scale;
            let dirty = RECT {
                left: (r.x * s).floor().max(0.0) as i32,
                top: (r.y * s).floor().max(0.0) as i32,
                right: (r.right().min(b.w) * s).ceil() as i32,
                bottom: (r.bottom().min(b.h) * s).ceil() as i32,
            };
            let all = self.all_apps();
            let mut c = self.gfx.begin(dirty)?;
            if region.is_some() {
                c.clip(Rect::new(
                    dirty.left as f32 / s,
                    dirty.top as f32 / s,
                    (dirty.right - dirty.left) as f32 / s,
                    (dirty.bottom - dirty.top) as f32 / s,
                ));
            }
            c.fill_rrect(b, 15.0, self.surface.tint(color, self.opacity, true, self.glass.is_some()));
            c.stroke_rrect(b.inset(0.5, 0.5), 14.5, self.surface.border(), 1.0);
            if let Some(start) = &self.start {
                let (rows, selected) = self
                    .popup
                    .as_ref()
                    .map_or((self.rows.as_slice(), self.selected), |p| (p.behind.as_slice(), Some(p.origin)));
                start.paint(
                    &mut c,
                    b,
                    rows,
                    selected,
                    color,
                    self.scroll,
                    if self.popup.is_some() { 1.0 } else { self.heat },
                    if self.popup.is_some() { None } else { self.from },
                );
                start.paint_drag(&mut c, b, rows, color, self.scroll);
            }
            if let Some(p) = &self.popup {
                c.fill_rrect(b, 15.0, Color::hex(0x06050B).with_alpha(0.29));
                c.fill_rrect(p.rect, 14.0, self.surface.background(color).with_alpha(0.97));
                c.stroke_rrect(p.rect.inset(0.5, 0.5), 13.5, Color::white(0.22), 1.0);
            }
            if self.start.is_none() || self.popup.is_some() {
                c.clip(b.inset(1.0, 6.0));
                if self.popup.is_none() {
                    c.translate(0.0, -self.scroll);
                }
                for (i, row) in self.rows.iter().enumerate() {
                    let r = row.rect;
                    let danger = row.warning();
                    c.set_alpha(if matches!(row.choice, Choice::Disabled) { 0.38 } else { 1.0 });
                    let ink = if danger {
                        self.season.menu_warning(self.surface.look().light)
                    } else {
                        color
                    };
                    if row.divider {
                        c.fill_rect(Rect::new(r.x + 9.0, r.y - 5.0, r.w - 18.0, 1.0), Color::white(0.13));
                    }
                    let hot = self.selected == Some(i) && !matches!(row.choice, Choice::Disabled);
                    if hot {
                        let fill = if danger || self.season != Season::None { ink } else { Color::white(1.0) };
                        c.fill_rrect(highlight(self.from, r, 1.0-(1.0-self.heat).powi(3)), 9.0, fill.with_alpha(0.07 + 0.07 * self.heat));
                    }
                    let ir = Rect::new(r.x + 10.0, r.center().y - 9.0, 18.0, 18.0);
                    let app = self.item.as_ref().filter(|_| i == 0);
                    if let Some(image) = app.and_then(|a| a.icon.as_ref()) {
                        c.image(image, ir, 4.0);
                    } else {
                        c.icon(row.icon, ir, ink);
                    }
                    let confirmation;
                    let label = if self.confirm && hot {
                        confirmation = format!("Confirm {}", row.label);
                        &confirmation
                    } else {
                        &row.label
                    };
                    let sub = matches!(row.choice, Choice::Windows(Command::Enter(_)));
                    if sub {
                        let x = r.right() - 19.0;
                        let y = r.center().y;
                        use poni_core::geom::Point;
                        for dy in [-4.0, 4.0] {
                            c.line(Point::new(x, y + dy), Point::new(x + 4.0, y), Color::white(0.75), 1.5);
                        }
                    }
                    let mut reserve = if sub { 66.0 } else { 50.0 };
                    let hint = row.shortcut();
                    let hint = if hint.is_empty() && hot && !sub { "Enter" } else { hint };
                    if !hint.is_empty() {
                        let style = TextStyle::new(12.0).right().color(palette::TEXT_DIM);
                        let width = c.measure(hint, &style, 160.0).0.ceil() + 2.0;
                        let needed = c.measure(label, &TextStyle::new(14.0).weight(Weight::Semibold), 500.0).0;
                        if needed + width + 12.0 <= r.w - reserve {
                            c.text(hint, Rect::new(r.right() - width - 12.0, r.y, width, r.h), &style);
                            reserve += width + 12.0;
                        }
                    }
                    if hot {
                        c.fill_rrect(Rect::new(r.x + 2.0, r.center().y - 8.0, 2.5, 16.0), 1.25, ink);
                    }
                    c.text(
                        label,
                        Rect::new(r.x + 39.0, r.y, (r.w - reserve).max(0.0), r.h),
                        &TextStyle::new(14.0)
                            .weight(if hot || app.is_some() { Weight::Semibold } else { Weight::Regular })
                            .color(if danger || self.season != Season::None { ink } else { Color::white(0.97) }),
                    );
                }
                c.reset_transform();
                c.unclip();
            }
            if self.content > b.h && self.popup.is_none() && !self.start.as_ref().is_some_and(|s| s.has_folder()) {
                let footer = if self.start.is_some() { launcher::FOOTER } else { 0.0 };
                let top = if all { 92.0 } else { 0.0 };
                let track = (b.h - footer - top - 30.0).max(0.0);
                c.fill_rrect(
                    Rect::new(
                        b.w - 5.0,
                        top + 15.0 + track * self.scroll / (self.content - footer - top),
                        2.0,
                        track * (b.h - footer - top) / (self.content - footer - top),
                    ),
                    1.0,
                    Color::white(0.38),
                );
            }
            if region.is_some() {
                c.unclip();
            }
        }
        self.gfx.end()?;
        if self.opening == 1.0 {
            self.place_glass(self.at.0, self.at.1, 1.0);
            self.gfx.present(self.at.0, self.at.1)
        } else {
            self.present()
        }
    }
    fn place_glass(&mut self, x: i32, y: i32, opacity: f32) {
        let Some(glass) = &mut self.glass else { return };
        let rect = RECT {
            left: x,
            top: y,
            right: x + self.frame.1,
            bottom: y + (self.bounds.h * self.scale).round() as i32,
        };
        if glass
            .set_opacity(opacity)
            .and_then(|_| glass.show(self.hwnd, rect, rect, (15.0 * self.scale).round() as i32))
            .is_err()
        {
            self.glass = None;
        }
    }
    fn present(&mut self) -> Result<()> {
        let remaining = 1.0 - self.opening * self.opening * (3.0 - 2.0 * self.opening);
        // Stay within the gap between the dock and the flyout.
        let offset = (remaining * 12.0 * self.scale).round() as i32;
        let (dx, dy) = match self.edge {
            DockEdge::Top => (0, -offset),
            DockEdge::Left => (-offset, 0),
            DockEdge::Right => (offset, 0),
            _ => (0, offset),
        };
        self.place_glass(self.at.0 + dx, self.at.1 + dy, 1.0 - remaining);
        self.gfx
            .present_layered(self.at.0 + dx, self.at.1 + dy, ((1.0 - remaining) * 255.0).round().max(1.0) as u8)
    }
    pub fn stop_scroll(&mut self) {
        self.scroll_to = None;
    }
    pub fn toggle(&mut self) {
        self.stop_scroll();
        self.child = None;
        self.closing = !self.closing;
    }
    pub fn closed(&self) -> bool {
        self.closing && self.opening == 0.0
    }
    pub fn closing(&self) -> bool {
        self.closing
    }
    pub fn advance(&mut self, watched: bool, now: f64, period: f64) -> bool {
        let child = self.child.as_mut().is_some_and(|m| m.advance(watched, now, period));
        let sliding = self.start.as_ref().is_some_and(|s| s.sliding());
        let scrolling = self.scroll_to.is_some();
        if !sliding && !scrolling && !self.closing && self.opening == 1.0 && self.heat == 1.0 {
            return child;
        }
        let dt = if watched {
            self.last_frame.map_or(period, |t| now - t).clamp(0.0, 0.05) as f32 * self.speed
        } else {
            1.0
        };
        self.opening = if self.closing {
            (self.opening - dt / 0.135).max(0.0)
        } else {
            (self.opening + dt / 0.19).min(1.0)
        };
        if (sliding || scrolling) && !self.closing {
            if sliding { self.advance_start(dt); }
            if scrolling { self.advance_scroll(dt); }
            self.heat = (self.heat + dt / 0.115).min(1.0);
            let _ = self.paint();
        } else if self.heat < 1.0 && !self.closing {
            self.heat = (self.heat + dt / 0.115).min(1.0);
            let region = self.selected.filter(|&i| self.opening == 1.0 && self.from.is_none()
                && !self.rows[i].footer() && !self.all_apps()).map(|i| {
                let mut r = self.rows[i].rect;
                if self.popup.is_none() && !self.in_folder() && !self.rows[i].footer() {
                    r.y -= self.scroll;
                }
                r.inset(-2.0, -2.0)
            });
            let _ = self.paint_region(region);
        } else if !self.closed() {
            let _ = self.present();
        }
        let again = if self.closing {
            !self.closed()
        } else {
            self.opening < 1.0 || self.heat < 1.0 || self.scroll_to.is_some()
        };
        let again = again || (!self.closing && self.start.as_ref().is_some_and(|s| s.sliding()));
        self.last_frame = again.then_some(now);
        again || child
    }
    pub fn point(&mut self, x: i32, y: i32) -> bool {
        let y = y as f32 / self.scale;
        if self.popup.is_none() && self.in_folder() {
            let hit = self.folder_hit(poni_core::geom::Point::new(x as f32 / self.scale, y));
            let changed = hit != self.selected;
            self.select(hit);
            return changed;
        }
        if self.all_apps() && y < 92.0 {
            let hit = self.rows.first().filter(|r| r.rect.contains(poni_core::geom::Point::new(x as f32 / self.scale, y))).map(|_| 0);
            let changed = hit != self.selected;
            self.select(hit);
            return changed;
        }
        let fixed = self.popup.is_some() || y >= self.bounds.h - self.footer_height();
        let p = poni_core::geom::Point::new(x as f32 / self.scale, y + if fixed { 0.0 } else { self.scroll });
        let hit = self
            .rows
            .iter()
            .position(|row| (self.popup.is_some() || !self.is_start() || row.footer() == fixed) && row.rect.contains(p));
        let changed = hit != self.selected;
        self.select(hit);
        changed
    }
    fn select(&mut self, index: Option<usize>) {
        if self.selected != index {
            self.from = self.selected.zip(index).and_then(|(old, new)| {
                let a = self.rows.get(old)?;
                let b = self.rows.get(new)?;
                (!a.footer() && !b.footer() && a.rect.w == b.rect.w && a.rect.h == b.rect.h
                    && (a.rect.y-b.rect.y).abs() <= a.rect.h*2.5 && (a.rect.x-b.rect.x).abs() <= a.rect.w*2.5)
                    .then(|| highlight(self.from, a.rect, 1.0-(1.0-self.heat).powi(3)))
            });
            self.selected = index;
            self.confirm = false;
            self.heat = if index.is_some() { 0.0 } else { 1.0 };
            let _ = self.paint();
        }
    }
    pub fn step(&mut self, down: bool) {
        let n = self.rows.len();
        if n == 0 {
            return;
        }
        let i = if down {
            (self.selected.unwrap_or(n - 1) + 1) % n
        } else {
            (self.selected.unwrap_or(0) + n - 1) % n
        };
        let i = (0..n)
            .map(|k| if down { (i + k) % n } else { (i + n - k) % n })
            .find(|&k| !matches!(self.rows[k].choice, Choice::Disabled));
        if let Some(i) = i {
            self.focus_row(i);
        }
    }

    // Left/Esc return from a submenu, Right expands a selected submenu.
    // Never turn an arrow key into a request to run a shell verb.
    pub fn context_arrow(&mut self, right: bool) -> bool {
        let Some(child) = &mut self.child else { return false };
        if right {
            return child
                .selected
                .is_some_and(|i| matches!(child.rows[i].choice, Choice::Windows(Command::Enter(_))));
        }
        if matches!(child.rows.first().map(|r| &r.choice), Some(Choice::Windows(Command::Back))) {
            child.selected = Some(0);
            true
        } else {
            self.child = None;
            false
        }
    }
}

// Pinning and launching are available even if the application is closed.
fn app_rows(add: &mut impl FnMut(&str, Icon, Choice, bool), app: &Item) {
    add(clean_label(&app.name), Icon::App, Choice::Open, false);
    add(
        if app.pinned { "Unpin from taskbar" } else { "Pin to taskbar" },
        if app.pinned { Icon::PinFill } else { Icon::Pin },
        Choice::Pin,
        false,
    );
}

impl DockWindow {
    #[cfg(test)]
    pub(super) fn check_context_actions(&mut self, app: usize, trash: usize) {
        use launcher::Tool;
        // Stop before dispatching programs, system keys or destructive verbs.
        let start = self.start_index().unwrap();
        self.menu(Some(start));
        let menu = self.menu.as_mut().unwrap();
        menu.check_row_hits();
        assert_eq!(menu.rows.len(), 18);
        for (i, row) in menu.rows.iter().enumerate() {
            let Choice::Tool(tool) = row.choice else { panic!("missing Win+X action") };
            assert!(matches!((i, tool),
                (0, Tool::Settings("appsfeatures")) | (1, Tool::Program("mblctr.exe"))
                | (2, Tool::Settings("powersleep")) | (3, Tool::Program("eventvwr.msc"))
                | (4, Tool::Settings("about")) | (5, Tool::Program("devmgmt.msc"))
                | (6, Tool::Settings("network-status")) | (7, Tool::Program("diskmgmt.msc"))
                | (8, Tool::Program("compmgmt.msc")) | (9, Tool::Terminal(false))
                | (10, Tool::Terminal(true)) | (11, Tool::Program("taskmgr.exe"))
                | (12, Tool::Settings("")) | (13, Tool::Key(b'E')) | (14, Tool::Key(b'S'))
                | (15, Tool::Key(b'R')) | (16, Tool::PowerMenu) | (17, Tool::Key(b'D'))
            ), "wrong action for {}", row.label);
        }
        menu.focus_row(16);
        assert!(matches!(self.choose_menu(), Action::None));
        let power = self.menu.as_mut().unwrap();
        power.check_row_hits();
        assert!(matches!(power.rows[0].choice, Choice::Tool(Tool::MainMenu)));
        assert_eq!(power.rows.len(), 6);
        for (i, op) in ["/l", "sleep", "/h", "/s", "/r"].iter().enumerate() {
            let menu = self.menu.as_mut().unwrap();
            menu.focus_row(i + 1);
            assert!(matches!(menu.rows[i + 1].choice, Choice::Tool(Tool::Power(s)) if s == *op));
            assert!(!menu.confirm);
            assert!(matches!(self.choose_menu(), Action::None));
            assert!(self.menu.as_ref().unwrap().confirm);
        }
        self.menu.as_mut().unwrap().focus_row(0);
        self.choose_menu();
        assert_eq!(self.menu.as_ref().unwrap().rows.len(), 18);

        self.menu(None);
        let bar = self.menu.as_mut().unwrap();
        bar.check_row_hits();
        assert!(matches!(bar.rows[1].choice, Choice::Manager));
        assert!(matches!(bar.rows[2].choice, Choice::Desktop));
        for i in [0, 3, 4] {
            self.menu(None);
            let menu = self.menu.as_mut().unwrap();
            assert!(matches!((i, &menu.rows[i].choice), (0, Choice::Settings) | (3, Choice::Restore) | (4, Choice::Quit)));
            menu.focus_row(i);
            assert!(matches!((i, self.choose_menu()), (0, Action::Settings) | (3, Action::Disable) | (4, Action::Quit)));
        }

        self.menu(Some(trash));
        let bin = self.menu.as_mut().unwrap();
        bin.check_row_hits();
        bin.bin_changed(Some(false));
        bin.focus_row(1);
        assert!(matches!(self.choose_menu(), Action::None));
        let bin = self.menu.as_mut().unwrap();
        bin.bin_changed(Some(true));
        bin.focus_row(1);
        assert!(matches!(bin.rows[1].choice, Choice::EmptyBin));
        assert!(matches!(self.choose_menu(), Action::EmptyBin));

        let pins = self.pins.clone();
        self.menu(Some(app));
        let menu = self.menu.as_mut().unwrap();
        menu.check_row_hits();
        assert!(matches!(menu.rows[0].choice, Choice::Open));
        assert!(matches!(menu.rows[1].choice, Choice::Pin));
        assert!(matches!(menu.rows[2].choice, Choice::WindowsOptions));
        assert!(menu.rows[3..].iter().all(|r| matches!(r.choice, Choice::Jump(_))));
        menu.focus_row(1);
        assert!(matches!(self.choose_menu(), Action::Pins(v) if v.len() + 1 == pins.len()));
        self.items[app].pinned = false;
        self.menu(Some(app));
        self.menu.as_mut().unwrap().focus_row(1);
        assert!(matches!(self.choose_menu(), Action::Pins(v) if v.contains(&self.items[app].path)));
        self.pins = pins;
        self.items[app].pinned = true;
        self.items[app].windows = vec![self.hwnd];
        self.menu(Some(app));
        let running = self.menu.as_mut().unwrap();
        let end = running.rows.len() - 1;
        assert!(matches!(running.rows[end - 1].choice, Choice::Close));
        assert!(matches!(running.rows[end].choice, Choice::End));
        running.focus_row(end);
        assert!(matches!(self.choose_menu(), Action::None));
        assert!(self.menu.as_ref().unwrap().confirm);
        self.menu = None;
        self.items[app].windows.clear();
    }

    pub fn show_context(&mut self, mut commands: Box<Commands>) -> Result<()> {
        if !self.menu.as_ref().is_some_and(|m| m.hwnd == commands.request.owner && !m.closing) {
            return Ok(());
        }
        let longest = commands.entries.iter().map(|e| e.label.chars().count()).max().unwrap_or(0);
        let width = (longest as f32 * 7.5 + 74.0)
            .clamp(274.0, 440.0)
            .min((self.monitor.rect.right - self.monitor.rect.left) as f32 / self.scale());
        let mut y = 7.0;
        let rows = commands
            .entries
            .drain(..)
            .map(|e| {
                if e.divider {
                    y += 9.0;
                }
                let rect = Rect::new(6.0, y, width - 12.0, MENU_ROW_H);
                y += MENU_ROW_H;
                Row {
                    rect,
                    label: e.label,
                    icon: e.icon,
                    divider: e.divider,
                    choice: e.command.map_or(Choice::Disabled, Choice::Windows),
                }
            })
            .collect();
        let child = Menu::create(self, None, width, y + 7.0, rows, None, None, Some(commands))?;
        self.menu.as_mut().unwrap().child = Some(Box::new(child));
        Ok(())
    }

    pub fn apply_pin(&mut self, path: String, unpin: bool) -> Vec<String> {
        if unpin {
            self.pins.retain(|p| !p.eq_ignore_ascii_case(&path));
        } else if !self.pins.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
            self.pins.push(path);
        }
        self.pins.clone()
    }
    pub fn choose_menu(&mut self) -> Action {
        let Some(menu) = self.menu.as_mut() else { return Action::None };
        if let Some(child) = &menu.child {
            let Some(i) = child.selected else { return Action::None };
            let Choice::Windows(cmd) = child.rows[i].choice else {
                return Action::None;
            };
            let mut child = menu.child.take().unwrap();
            return Action::WindowsCommand(child.commands.take().unwrap(), cmd);
        }
        let Some(i) = menu.selected else { return Action::None };
        menu.scroll_to = None;
        if menu.closing || matches!(menu.rows[i].choice, Choice::Disabled) {
            return Action::None;
        }
        if matches!(menu.rows[i].choice, Choice::WindowsOptions) {
            let Some(item) = &menu.item else { return Action::None };
            let path = item.path.clone();
            let hwnd = menu.hwnd;
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            return Action::WindowsMenu(dock_context::Request::new(self, hwnd, &path, false, pt));
        }
        if matches!(menu.rows[i].choice, Choice::RestoreStartPins) {
            return Action::RestoreStartPins;
        }
        if matches!(menu.rows[i].choice, Choice::Power) {
            menu.power_popup(i);
            return Action::None;
        }
        if menu.navigate(i) {
            return Action::None;
        }
        if matches!(menu.rows[i].choice, Choice::End | Choice::Tool(launcher::Tool::Power(_))) && !menu.confirm {
            menu.confirm = true;
            let _ = menu.paint();
            return Action::None;
        }
        let (choice, item, owners) = if menu.is_start()
            && !matches!(
                menu.rows[i].choice,
                Choice::Native | Choice::Pin | Choice::Tool(launcher::Tool::Power(_))
            ) {
            // Launch immediately while the existing bitmap fades out.
            menu.toggle();
            (menu.rows[i].choice.clone(), None, Vec::new())
        } else {
            let mut menu = self.menu.take().unwrap();
            (menu.rows.remove(i).choice, menu.item.take(), std::mem::take(&mut menu.owners))
        };
        match choice {
            Choice::Account => launcher::Tool::Settings("yourinfo").run(),
            Choice::Downloads => {
                crate::shell::open(&crate::paths::media_downloads_dir().to_string_lossy());
            }
            Choice::Tool(tool) => tool.run(),
            Choice::Recycle => dock_bin::open(),
            Choice::EmptyBin => return Action::EmptyBin,
            Choice::Native => Self::win_key(None),
            Choice::Tile(tile) => tile.open(),
            Choice::Settings => return Action::Settings,
            Choice::Restore => return Action::Disable,
            Choice::Quit => return Action::Quit,
            Choice::Desktop => Self::win_key(Some(b'D')),
            Choice::Manager => {
                let _ = std::process::Command::new("taskmgr.exe").spawn();
            }
            Choice::Jump(action) => {
                let _ = crate::dock_jump::launch_item(&action);
            }
            choice => {
                if let Some(item) = item {
                    match choice {
                        Choice::Pin => {
                            let path = if !item.pinned && item.app_id.contains('!') && !item.path.to_ascii_lowercase().ends_with(".lnk") {
                                format!("shell:AppsFolder\\{}", item.app_id)
                            } else {
                                item.path
                            };
                            return Action::Pins(self.apply_pin(path, item.pinned));
                        }
                        Choice::Open => {
                            if let Some(app) = self.items.iter_mut().find(|it| it.button == Button::App && it.path == item.path) {
                                app.motion.hop = f32::EPSILON;
                            }
                            launch(&item);
                        }
                        Choice::Close | Choice::End => {
                            for (hwnd, owner) in owners {
                                unsafe {
                                    let mut pid = 0;
                                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                                    if pid == 0 || pid != owner || pid == std::process::id() {
                                        continue;
                                    }
                                    if matches!(choice, Choice::Close) {
                                        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                                    } else if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                                        // Never terminate a shared shell host on behalf of one window.
                                        if crate::services::sysmon::exe_path(pid)
                                            .is_some_and(|path| path.eq_ignore_ascii_case(&item.exe) && can_end(&path))
                                        {
                                            let _ = TerminateProcess(handle, 1);
                                        }
                                        let _ = windows::Win32::Foundation::CloseHandle(handle);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Action::None
    }
}
