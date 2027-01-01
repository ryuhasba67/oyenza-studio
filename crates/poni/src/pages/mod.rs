//! Expanded-island pages. Each page module exposes:
//!
//! ```ignore
//! pub fn height(st: &AppState) -> f32;                        // content height (DIPs)
//! pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect);    // draw + handle input
//! ```
//!
//! Pages mutate `AppState` directly for local state and push
//! [`crate::commands::Command`]s for side effects (media control, opening
//! files, saving, …).

pub mod caffeine;
pub mod control;
pub mod search;
#[cfg(windows)]
pub mod clips;
pub mod card;
pub mod downloads;
pub mod downloads_offer;
pub mod focus;
pub mod health;
pub mod media;
pub mod notifications;
pub mod home;
pub mod oyenza;
pub mod prayer;
pub mod settings;
pub mod shelf;
pub mod stocks;
pub mod system;
pub mod tasks;
pub mod today;
pub mod usage;

use crate::commands::Command;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, Input, Ui};
use poni_core::datetime::{fmt_clock, fmt_date_short};
use poni_core::geom::{lerp, palette, Color, Point, Rect};

#[derive(Clone, Debug, Default)]
pub(crate) struct ScrollMotion {
    shown: f32,
    last: f64,
}

impl ScrollMotion {
    fn offset(&mut self, ui: &mut Ui, target: f32, max: f32, jump: bool) -> f32 {
        let dt = (ui.now - self.last).clamp(0.0, 1.0 / 30.0) as f32;
        self.last = ui.now;
        let (shown, moving) = if jump { (target, false) } else { tasks::glide(self.shown.clamp(0.0, max), target, dt) };
        if moving { ui.request_anim(); }
        self.shown = shown;
        shown
    }
}

/// Height of the header band (tabs + clock) above the page content. The
/// header row itself is a fixed 36 DIPs ([`header_rect`]); the rest is the
/// 12 DIP gap between the tab pills and the first line of content.
pub const HEADER_H: f32 = 50.0;
/// Height of the header row (the 28 DIP tab pills sit centred in it).
const HEADER_ROW_H: f32 = 36.0;
/// Horizontal padding inside the expanded island, also used below the content.
pub const PAD: f32 = 18.0;

/// The header row inside the expanded island `body`. Fixed size, so changing
/// [`HEADER_H`] only moves the content, never the tabs.
pub fn header_rect(body: Rect) -> Rect {
    Rect::new(body.x + PAD - 6.0, body.y + 6.0, body.w - 2.0 * PAD + 12.0, HEADER_ROW_H)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageKind {
    Media,
    Today,
    Shelf,
    Tasks,
    Focus,
    /// AI usage: how much of each AI coding plan is left (`pages::usage`).
    /// Part of Studio Pro: in the row with it, until switched off.
    Ai,
    /// Oyenza, with Oyen himself as its tab (`oyen::tab`): signed out, the
    /// way to sign in; signed in, the money by day.
    Oyenza,
    /// Volume, output device, Wi-Fi and Bluetooth (fork).
    Control,
    /// Search apps and settings; also opened by Alt+Space (fork).
    Search,
    Clipboard,
    /// The Health add-on's page, while it is on ([`tabs`]): the steps
    /// Oyenza sends, so its tab sits beside Oyenza's.
    Health,
    /// The IELTS add-on's page, while it is on ([`tabs`]): Oyen as an IELTS
    /// Speaking examiner, through the Oyenza account, so its tab follows
    /// Oyenza's and Health's.
    Ielts,
    /// The Meeting notes add-on's page, while it is on ([`tabs`]; Windows):
    /// Oyen listens to a meeting and the Oyenza account writes its notes, so
    /// its tab follows IELTS'.
    Notes,
    /// System monitor, controlled by the Tabs switch.
    System,
    /// The teleprompter: a script read under the webcam.
    Script,
    /// Screen recording with Oyenza Studio Recorder, while its add-on is on
    /// ([`tabs`]): what to record, then the recording under way.
    Record,
    /// Prayer times, while that add-on is on ([`tabs`]).
    Prayer,
    /// The IHSG and the person's stocks, while the Stocks add-on is on ([`tabs`]).
    Stocks,
    /// The day's caffeine, while the Caffeine add-on is on ([`tabs`]).
    Caffeine,
    /// Links to save as video or sound, while the Downloader add-on is on ([`tabs`]).
    Downloads,
    /// Which apps' notifications show on the island, while Notifications is
    /// on ([`tabs`]; Windows' Store copy only).
    Notifications,
    /// Legacy render fixtures only. This key is excluded from ALL.
    Addons,
    /// Behind the gear on the right of the header, never in the tab row.
    Settings,
}

impl PageKind {
    /// Only these pages can be restored from disk or reached through the header.
    pub const ALL: [PageKind; 12] = [
        PageKind::Oyenza,
        PageKind::Control,
        PageKind::Search,
        PageKind::Clipboard,
        PageKind::Media,
        PageKind::Today,
        PageKind::Shelf,
        PageKind::Tasks,
        PageKind::Focus,
        PageKind::System,
        PageKind::Notifications,
        PageKind::Settings,
    ];

    pub fn key(self) -> &'static str {
        match self {
            PageKind::Media => "media",
            PageKind::Focus => "focus",
            PageKind::Ai => "ai",
            PageKind::Health => "health",
            PageKind::Ielts => "ielts",
            PageKind::Notes => "notes",
            PageKind::Shelf => "shelf",
            PageKind::Tasks => "tasks",
            PageKind::Today => "today",
            PageKind::System => "system",
            PageKind::Script => "script",
            PageKind::Record => "record",
            PageKind::Oyenza => "oyenza",
            PageKind::Control => "control",
            PageKind::Search => "search",
            PageKind::Clipboard => "clipboard",
            PageKind::Prayer => "prayer",
            PageKind::Stocks => "stocks",
            PageKind::Caffeine => "caffeine",
            PageKind::Downloads => "downloads",
            PageKind::Notifications => "notifications",
            PageKind::Addons => "addons",
            PageKind::Settings => "settings",
        }
    }

    pub fn from_key(s: &str) -> PageKind {
        let s = s.trim();
        Self::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(s)).unwrap_or(PageKind::Media)
    }

    pub fn title(self) -> &'static str {
        match self {
            PageKind::Media => "Music",
            PageKind::Focus => "Focus",
            PageKind::Ai => "AI",
            PageKind::Health => "Health",
            PageKind::Ielts => "IELTS",
            PageKind::Notes => "Notes",
            PageKind::Shelf => "Shelf",
            PageKind::Tasks => "Tasks",
            PageKind::Today => "Today",
            PageKind::System => "System",
            PageKind::Script => "Script",
            PageKind::Record => "Record",
            PageKind::Oyenza => "Home",
            PageKind::Control => "Control",
            PageKind::Search => "Search",
            PageKind::Clipboard => "Clipboard",
            PageKind::Prayer => "Prayer",
            PageKind::Stocks => "Stocks",
            PageKind::Caffeine => "Caffeine",
            PageKind::Downloads => "Downloads",
            PageKind::Notifications => "Notifications",
            PageKind::Addons => "Add-ons",
            PageKind::Settings => "Settings",
        }
    }

    fn tab_label(self) -> &'static str {
        if self == Self::Notifications { "Noti" } else { self.title() }
    }

    pub fn icon(self) -> Icon {
        match self {
            PageKind::Media => Icon::Music,
            PageKind::Focus => Icon::Timer,
            PageKind::Ai => Icon::Ai,
            PageKind::Health => Icon::Steps,
            PageKind::Ielts => Icon::Mic,
            PageKind::Notes => Icon::Notes,
            PageKind::Shelf => Icon::Tray,
            PageKind::Tasks => Icon::ListChecks,
            PageKind::Today => Icon::Calendar,
            PageKind::System => Icon::Gauge,
            PageKind::Script => Icon::Script,
            PageKind::Record => Icon::Recorder,
            PageKind::Oyenza => Icon::Wallet,
            PageKind::Control => Icon::Sliders,
            PageKind::Search => Icon::Search,
            PageKind::Clipboard => Icon::Clipboard,
            PageKind::Prayer => Icon::Moon,
            PageKind::Stocks => Icon::Stocks,
            PageKind::Caffeine => Icon::Coffee,
            PageKind::Downloads => Icon::Download,
            PageKind::Notifications => Icon::Bell,
            PageKind::Addons => Icon::Addons,
            PageKind::Settings => Icon::Gear,
        }
    }

    pub fn tab_index(self, st: &AppState) -> usize {
        if !self.tabbed() { return usize::MAX; }
        let order = &st.settings.tab_order;
        order.iter().position(|key| key == self.key()).unwrap_or_else(|| {
            order.len() + Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
        })
    }

    /// Has a tab in the header's row (Settings has the gear instead).
    pub fn tabbed(self) -> bool {
        self != PageKind::Settings
    }

    /// Both settings views use the same list of tab switches.
    pub const HIDEABLE: [PageKind; 9 + cfg!(windows) as usize] = [
        PageKind::Search,
        #[cfg(windows)]
        PageKind::Clipboard,
        PageKind::Media,
        PageKind::Today,
        PageKind::Shelf,
        PageKind::Tasks,
        PageKind::Focus,
        // Fork: these can be switched off too. Notifications stays last.
        PageKind::Control,
        PageKind::System,
        PageKind::Notifications,
    ];

    pub fn hideable(self) -> bool {
        Self::HIDEABLE.contains(&self)
    }
}

/// Visible tabs in header order.
pub fn tabs(st: &AppState) -> Vec<PageKind> {
    row(st, Some(st.page))
}

/// The bell also explains package requirements on standard Windows builds.
pub fn hideable_tabs(_st: &AppState) -> &'static [PageKind] {
    &PageKind::HIDEABLE
}

/// Where the island goes when its current tab is switched off.
pub fn first_tab(st: &AppState) -> PageKind {
    // Home is always available.
    row(st, None)[0]
}

fn row(st: &AppState, open: Option<PageKind>) -> Vec<PageKind> {
    let mut pages: Vec<_> = PageKind::ALL
        .into_iter()
        .filter(|&p| match p {
            PageKind::Clipboard => cfg!(windows) && !st.tab_hidden(p),
            PageKind::System | PageKind::Notifications => !st.tab_hidden(p),
            p if p.hideable() => !st.tab_hidden(p) || open == Some(p),
            p => p.tabbed(),
        })
        .collect();
    if !st.settings.tab_order.is_empty() { pages.sort_by_cached_key(|p| p.tab_index(st)); }
    pages
}

fn move_tab(st: &mut AppState, source: PageKind, dest: PageKind) {
    if source == dest { return; }
    let mut pages: Vec<_> = PageKind::ALL.into_iter().filter(|p| p.tabbed()).collect();
    pages.sort_by_key(|p| p.tab_index(st));
    let Some(i) = pages.iter().position(|p| *p == source) else { return };
    let Some(j) = pages.iter().position(|p| *p == dest) else { return };
    pages.remove(i);
    pages.insert(j, source);
    st.settings.tab_order = pages.into_iter().map(|p| p.key().to_owned()).collect();
    st.cmd(Command::SaveSettings);
}

/// The tab after (or before) `p` among [`tabs`], wrapping around.
pub fn step_tab(p: PageKind, st: &AppState, forward: bool) -> PageKind {
    let tabs = tabs(st);
    let n = tabs.len();
    let i = tabs.iter().position(|t| *t == p).unwrap_or(0);
    tabs[if forward { (i + 1) % n } else { (i + n - 1) % n }]
}

pub fn content_height(p: PageKind, st: &AppState) -> f32 {
    match p {
        PageKind::Media => media::height(st),
        PageKind::Focus => focus::height(st),
        PageKind::Shelf => shelf::height(st),
        PageKind::Tasks => tasks::height(st),
        PageKind::Today => today::height(st),
        PageKind::System => system::height(st),
        PageKind::Oyenza => home::height(st),
        PageKind::Control => control::height(st),
        PageKind::Search => search::height(st),
        PageKind::Clipboard => 246.0,
        PageKind::Notifications => notifications::height(st),
        PageKind::Settings => settings::height(st),
        _ => 0.0,
    }
}

/// The next time (mono seconds) the expanded `page` changes on its own and
/// needs a frame without input, if any (e.g. an Undo pill expiring). Meant
/// for the app's wake timer; until it asks, such changes show on the next
/// repaint.
pub fn next_wake(page: PageKind, st: &AppState, still: bool) -> Option<f64> {
    let wake = match page {
        PageKind::Tasks => tasks::next_wake(st),
        PageKind::Shelf => shelf::next_wake(st),
        PageKind::Oyenza => home::next_wake(st),
        PageKind::Control => control::next_wake(st),
        PageKind::Search => search::next_wake(st),
        PageKind::Settings => settings::next_wake(st),
        PageKind::Today => today::next_wake(st),
        _ => None,
    };
    // Oyen in the Oyenza tab (and beside the pin in his theme) blinks and
    // flicks an ear now and then; asleep at night, he stays still.
    let oyen = (!still && !crate::activities::night(st)).then(|| crate::oyen::next_rest_move(st.now));
    match (wake, oyen) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// A page switch in progress: the page we came from, 0..1 progress, and the
/// slide direction (+1 = moving to a tab on the right).
#[derive(Clone, Copy, Debug)]
pub struct PageTransition {
    pub from: PageKind,
    pub t: f32,
    pub dir: f32,
}

/// How far (DIPs) pages slide during a switch.
const SLIDE: f32 = 20.0;
/// The old page is gone by this much of the switch...
const OUT_END: f32 = 0.4;
/// ...while the new one fades in over this window.
const IN_START: f32 = 0.1;
const IN_LEN: f32 = 0.5;
/// The header's selection pill and labels settle by this much of the switch.
const TABS_END: f32 = 0.6;

/// Draw the header and the active page inside the expanded island `body`.
/// During a page switch the old page fades out sliding away while the new
/// one fades in; the old page is drawn without input (it can't be clicked).
/// `body` is the island at its final size, so nothing reflows while it opens.
pub fn draw_expanded(ui: &mut Ui, st: &mut AppState, body: Rect, page: PageKind, transition: Option<PageTransition>) {
    if crate::pill::expanded::draw(ui, st, body, page, transition) {
        return;
    }
    let tr = transition.filter(|tr| tr.t < 1.0 && tr.from != page);
    let header = header_rect(body);
    let tip = draw_header(ui, st, header, page, tr);
    draw_pages(ui, st, body, header, page, tr);
    // Hover labels sit on top of the page, outside the content clip.
    if let Some(tip) = tip {
        draw_tip(ui, header, &tip);
    }
}

/// The page content's rect inside the expanded island `body`: below the
/// header band, `PAD` in from the sides and the bottom.
pub(crate) fn content_area(body: Rect) -> Rect {
    Rect::new(body.x + PAD, body.y + HEADER_H, body.w - 2.0 * PAD, (body.h - HEADER_H - PAD).max(0.0))
}

/// The active page in [`content_area`], clipped to the island below the
/// `header` row. During the page switch `tr` (one in progress, as
/// [`draw_expanded`] filters it) the old page fades out sliding away while
/// the new one fades in. Every theme's frame draws its pages with this, so
/// a switch moves the same in all of them.
pub(crate) fn draw_pages(ui: &mut Ui, st: &mut AppState, body: Rect, header: Rect, page: PageKind, tr: Option<PageTransition>) {
    let area = content_area(body);
    // Content may reach a little above `area` (text boxes whose cap height,
    // not their line box, sits on the content top) but never into the tabs.
    let clip_top = header.bottom() + 2.0;
    ui.c.clip(Rect::new(body.x, clip_top, body.w, (body.bottom() - clip_top).max(0.0)));
    match tr {
        Some(tr) => {
            // Overlapping smoothstep fades: the summed opacity stays at or
            // above about 0.5, so dense pages don't dip into a muddy grey.
            let out_a = 1.0 - smoothstep(tr.t / OUT_END);
            let in_a = smoothstep((tr.t - IN_START) / IN_LEN);
            let base = ui.c.alpha();
            // Restore (never reset) the transform: the app may be scaling the
            // whole island content while it opens.
            let m0 = ui.c.save_transform();
            if out_a > 0.0 {
                // Outgoing page: ghost UI (no input, throwaway hit list).
                let mut ghost_input = Input::default();
                let mut ghost_hits = Vec::new();
                let now = ui.now;
                let mut ghost = Ui::new(&mut *ui.c, &mut ghost_input, &mut ghost_hits, now);
                ghost.c.set_alpha(base * out_a);
                ghost.c.translate(-tr.dir * SLIDE * (1.0 - out_a), 0.0);
                draw_page(&mut ghost, st, area, tr.from);
                ghost.c.restore_transform(m0);
            }
            // The new page always draws (even fully transparent) so its hit
            // regions and animation state stay continuous.
            ui.c.set_alpha(base * in_a);
            ui.c.translate(tr.dir * SLIDE * (1.0 - in_a), 0.0);
            draw_page(ui, st, area, page);
            ui.c.restore_transform(m0);
            ui.c.set_alpha(base);
            ui.request_anim();
        }
        None => draw_page(ui, st, area, page),
    }
    ui.c.unclip();
}

pub(crate) fn draw_page(ui: &mut Ui, st: &mut AppState, area: Rect, page: PageKind) {
    match page {
        PageKind::Media => media::draw(ui, st, area),
        PageKind::Focus => focus::draw(ui, st, area),
        PageKind::Shelf => shelf::draw(ui, st, area),
        PageKind::Tasks => tasks::draw(ui, st, area),
        PageKind::Today => today::draw(ui, st, area),
        PageKind::System => system::draw(ui, st, area),
        PageKind::Oyenza => home::draw(ui, st, area),
        PageKind::Control => control::draw(ui, st, area),
        PageKind::Search => search::draw(ui, st, area),
        #[cfg(windows)]
        PageKind::Clipboard => clips::draw(ui, st, area),
        PageKind::Notifications => notifications::draw(ui, st, area),
        PageKind::Settings => settings::draw(ui, st, area),
        _ => {}
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Round to the device-pixel grid.
pub(crate) fn snap(v: f32, scale: f32) -> f32 {
    (v * scale).round() / scale
}

// ---------------------------------------------------------------- header

const TAB_H: f32 = 28.0;
/// Inactive tabs are bare icons in a 30 DIP slot.
const TAB_W: f32 = 30.0;
const TAB_GAP: f32 = 2.0;
const TAB_ICON: f32 = 16.0;
/// Oyen's head in the Oyenza tab (a little wider than the icons: his ears
/// take the top of it).
const OYEN_TAB_W: f32 = 18.0;
/// The active tab's label starts this far in and ends `TAB_LABEL_END` before its edge.
const TAB_LABEL_X: f32 = 28.0;
const TAB_LABEL_END: f32 = 12.0;
/// Clock to date, and clock to the header buttons.
const DATE_GAP: f32 = 12.0;
const PIN_GAP: f32 = 10.0;
const PIN: f32 = 28.0;
const GEAR: f32 = 28.0;
const GEAR_GAP: f32 = 2.0;
/// His theme: Oyen peeks up beside the pin, as he does beside the clock when
/// the island is closed.
const OYEN_W: f32 = 24.0;
const OYEN_GAP: f32 = 6.0;
/// Hover labels: dwell, fade-in, capsule metrics.
const TIP_DELAY: f64 = 0.4;
const TIP_FADE: f64 = 0.12;
pub(crate) const TIP_H: f32 = 22.0;
pub(crate) const TIP_PAD: f32 = 8.0;
const TIP_RADIUS: f32 = 8.0;
/// White 0.16 over the black island, made opaque so page text can't show through.
pub(crate) const TIP_FILL: Color = Color::rgba(0.16, 0.16, 0.16, 1.0);
/// Header actions follow the tab slots.
const PIN_SLOT: usize = PageKind::ALL.len();
const GEAR_SLOT: usize = PIN_SLOT + 1;
const HIDE_SLOT: usize = GEAR_SLOT + 1;
pub const HIDE_ID: &str = "header.hide";
/// The Settings button's widget id (the self-test clicks it).
pub const GEAR_ID: &str = "header.gear";

/// A hover label waiting to be painted above the page.
pub(crate) struct Tip {
    pub(crate) anchor: Rect,
    pub(crate) text: &'static str,
    pub(crate) alpha: f32,
}

/// Tab slots (x, width) of `tabs`, with `active` showing its label.
fn tab_layout(ui: &mut Ui, area: Rect, tabs: &[PageKind], active: PageKind, label_st: &TextStyle, scale: f32, slot_w: f32) -> Vec<(f32, f32)> {
    let mut x = area.x;
    let available = area.w - (tabs.len() - 1) as f32 * (slot_w + TAB_GAP);
    tabs.iter()
        .map(|&p| {
            let w = if p == active {
                let label = TAB_LABEL_X + ui.c.measure(p.tab_label(), label_st, 200.0).0 + TAB_LABEL_END;
                if label <= available { snap(label, scale) } else { slot_w }
            } else { slot_w };
            let slot = (snap(x, scale), w);
            x += w + TAB_GAP;
            slot
        })
        .collect()
}

fn tab_drag(input: &Input, tabs: &[Rect]) -> Option<(usize, usize, f32)> {
    let (id, point) = match input.released {
        Some(up) => up,
        None if input.down => (input.pressed_id?, input.mouse?),
        _ => return None,
    };
    let offset = point.x - input.press_pos?.x;
    if offset.abs() < 5.0 { return None; }
    let src = (0..tabs.len()).find(|&i| wid_n("tab", i as u64) == id)?;
    let first = tabs.first()?;
    if (point.y - first.center().y).abs() > TAB_H || point.x < first.x - 10.0 || point.x > tabs.last()?.right() + 10.0 {
        return None;
    }
    let dst = tabs.iter().position(|r| point.x < r.right() + TAB_GAP * 0.5).unwrap_or(tabs.len() - 1);
    Some((src, dst, offset))
}

/// Tabs on the left; pin, date and clock on the right. During a page switch
/// the tabs re-flow, the selection pill slides and the labels cross-fade.
/// Returns the hover label to paint once the page is drawn.
pub(crate) fn draw_header(ui: &mut Ui, st: &mut AppState, r: Rect, page: PageKind, tr: Option<PageTransition>) -> Option<Tip> {
    let scale = ui.c.scale().max(0.5);
    let cy = r.center().y;
    let label_st = TextStyle::body().weight(Weight::Semibold);
    let from = tr.map_or(page, |t| t.from);
    let e = tr.map_or(1.0, |t| ease_out_cubic(t.t / TABS_END));
    let row = self::tabs(st);
    // Keep all three targets stationary, even during page switches. At the
    // minimum width the active tab can use its icon alone.
    let gear_r = Rect::new(snap(r.right() - 4.0 - GEAR, scale), cy - GEAR / 2.0, GEAR, GEAR);
    let pin_r = Rect::new(snap(gear_r.x - GEAR_GAP - PIN, scale), cy - PIN / 2.0, PIN, PIN);
    let hide_r = Rect::new(snap(pin_r.x - GEAR_GAP - PIN, scale), cy - PIN / 2.0, PIN, PIN);
    let right = hide_r.x - PIN_GAP;
    let time = fmt_clock(&st.local, st.settings.use_24h);
    let time_st = TextStyle::body().weight(Weight::Semibold).tabular().right();
    let tw = ui.c.measure(&time, &time_st, 200.0).0;
    let date = fmt_date_short(&st.local);
    let date_st = TextStyle::footnote().color(palette::TEXT_DIM).right();
    let dw = ui.c.measure(&date, &date_st, 200.0).0;
    let date_left = right - tw - DATE_GAP - dw;
    let honey = st.settings.theme == poni_core::settings::Theme::Honey;
    let gap = if honey { 15.0 } else { OYEN_GAP };
    let room = if honey { OYEN_W + gap + 12.0 } else { 8.0 };
    // Keep the bee and date in place across page switches. Tighten only
    // inactive Honey slots on crowded headers, never below 24 DIPs.
    let slot_w = if honey && row.len() > 1 {
        let free = date_left - r.x - room - 86.0;
        (free / (row.len() - 1) as f32 - TAB_GAP).floor().clamp(24.0, TAB_W)
    } else { TAB_W };
    let area = Rect { w: hide_r.x - r.x - 8.0, ..r };
    let lay_from = tab_layout(ui, area, &row, from, &label_st, scale, slot_w);
    let lay_to = if from == page { lay_from.clone() } else { tab_layout(ui, area, &row, page, &label_st, scale, slot_w) };
    let mut tabs: Vec<Rect> =
        (0..row.len()).map(|i| Rect::new(lerp(lay_from[i].0, lay_to[i].0, e), cy - TAB_H / 2.0, lerp(lay_from[i].1, lay_to[i].1, e), TAB_H)).collect();
    // A page that isn't in the row (Oyenza right after signing out) counts as the first tab.
    let place = |p: PageKind| row.iter().position(|t| *t == p).unwrap_or(0);
    let (fi, pi) = (place(from), place(page));
    let tabs_end = tabs[tabs.len() - 1].right();
    let drag = tab_drag(ui.input, &tabs);
    if let Some((src, dst, dx)) = drag {
        if ui.input.released.is_some() {
            move_tab(st, row[src], row[dst]);
            ui.request_repaint();
        }
        let stride = tabs[src].w + TAB_GAP;
        if src < dst {
            for rect in &mut tabs[src + 1..=dst] { rect.x -= stride; }
        } else {
            for rect in &mut tabs[dst..src] { rect.x += stride; }
        }
        tabs[src].x = (tabs[src].x + dx).clamp(r.x, (tabs_end - tabs[src].w).max(r.x));
    }
    // How much the selection sits on the gear (Settings) rather than on a tab.
    let on_gear = |p: PageKind| if p.tabbed() { 0.0 } else { 1.0 };
    let gear_k = lerp(on_gear(from), on_gear(page), e);

    // Selection pill, gliding from the old tab to the new one. To or from
    // Settings it stays on its tab and fades while the gear takes it.
    let (a, b) = (if from.tabbed() { fi } else { pi }, if page.tabbed() { pi } else { fi });
    let pill = if drag.is_some() { tabs[pi] } else {
        Rect::new(lerp(lay_from[a].0, lay_to[b].0, e), cy - TAB_H / 2.0, lerp(lay_from[a].1, lay_to[b].1, e), TAB_H)
    };
    if gear_k < 1.0 {
        ui.c.with_alpha(1.0 - gear_k, |c| c.fill_rrect(pill, TAB_H / 2.0, Color::white(0.14)));
    }

    // Each opening of the island is Oyen's arrival in his tab.
    if st.ui.oyen_tab.is_none() {
        st.ui.oyen_tab = Some((crate::oyen::TabMove::Arrive, ui.now));
    }
    let mut hover: Option<(usize, Rect)> = None;
    for (i, &p) in row.iter().enumerate() {
        let tr = tabs[i];
        let (resp, fx) = ui.action(wid_n("tab", i as u64), tr);
        if drag.is_some_and(|(src, _, _)| src == i) { continue; }
        let active = p == page;
        if !active && drag.is_none() {
            if fx.hot > 0.0 { ui.c.fill_rrect(fx.surface(tr), TAB_H / 2.0, palette::SURFACE.mul_alpha(fx.hot)); }
            if resp.hovered { hover = Some((i, tr)); }
        }
        if p == PageKind::Oyenza {
            draw_oyen_tab(ui, st, r, tr);
        } else {
            let k = if active { e } else if from.tabbed() && i == fi { 1.0 - e } else { 0.0 };
            let ic = Color::lerp(palette::TEXT_FAINT, palette::TEXT, k.max(fx.hot));
            let ix = snap(tr.x + (tr.w.min(TAB_W) - TAB_ICON) / 2.0, scale);
            ui.c.icon(p.icon(), fx.icon(Rect::new(ix, snap(cy - TAB_ICON / 2.0, scale), TAB_ICON, TAB_ICON)), ic);
        }
        if resp.clicked && !active && drag.is_none() {
            st.cmd(Command::SetPage(p));
            if p == PageKind::Oyenza {
                st.ui.oyen_tab = Some((crate::oyen::TabMove::Picked, ui.now));
            }
        }
    }
    if from.tabbed() && (fi != pi || !page.tabbed()) {
        draw_tab_label(ui, from, tabs[fi], &label_st, 1.0 - e);
    }
    if page.tabbed() && !drag.is_some_and(|(src, _, _)| src == pi) {
        draw_tab_label(ui, page, tabs[pi], &label_st, e);
    }

    if let Some((src, _, _)) = drag {
        let tab = tabs[src];
        let p = row[src];
        ui.c.fill_rrect(tab, TAB_H * 0.5, Color::lerp(ui.c.look().ground, st.accent, 0.24));
        ui.c.stroke_rrect(tab.inset(0.5, 0.5), TAB_H * 0.5, st.accent.with_alpha(0.85), 1.0);
        if p == PageKind::Oyenza {
            draw_oyen_tab(ui, st, r, tab);
        } else {
            ui.c.icon(p.icon(), Rect::from_center(Point::new(tab.x + tab.w.min(TAB_W) * 0.5, cy), TAB_ICON, TAB_ICON), palette::TEXT);
        }
        if p == page { draw_tab_label(ui, p, tab, &label_st, 1.0); }
    }

    // Give optional details only the space left between tabs and actions.
    if right - tw > tabs_end + 8.0 {
        ui.c.text(&time, Rect::new(right - tw - 4.0, r.y, tw + 4.0, r.h), &time_st);
    }
    let mut left = right - tw;

    let shows_date = |p: PageKind| if p == PageKind::Today { 0.0 } else { 1.0 };
    let date_k = lerp(shows_date(from), shows_date(page), e);
    if date_k > 0.0 && date_left > tabs_end + room {
        let date_r = Rect::new(date_left - 2.0, r.y, dw + 2.0, r.h);
        ui.c.with_alpha(date_k, |c| c.text(&date, date_r, &date_st));
        left = lerp(left, date_left, date_k);
    }

    let oyen_cx = left - gap - OYEN_W / 2.0;
    if crate::oyen::on(st.settings.theme) && oyen_cx - OYEN_W / 2.0 > tabs_end + 12.0 {
        // Eyes on the cursor while it is over the island; asleep at night.
        let look = ui.input.mouse.map(|p| ((p.x - r.center().x) / (r.w / 2.0)).clamp(-1.0, 1.0));
        let (frame, moving) = crate::oyen::rest((!ui.input.still && !st.saving_effects()).then_some(st.now), st.local.hour < 5, look);
        if moving {
            ui.request_live();
        }
        crate::oyen::peek(ui.c, &frame, oyen_cx, cy + 9.0, OYEN_W, r.y, crate::seasonal::Season::of(st.settings.theme));
    }
    let hide = ui.icon_button(wid(HIDE_ID), hide_r, Icon::ChevronUp, palette::TEXT_DIM, 17.0);
    if hide.hovered {
        hover = Some((HIDE_SLOT, hide_r));
    }
    if hide.clicked {
        st.cmd(Command::HideIsland);
        ui.request_repaint();
    }
    if pin_r.x > tabs_end + 8.0 {
        let pinned = st.pinned;
        let (icon, color) = if pinned { (Icon::PinFill, st.accent) } else { (Icon::Pin, palette::TEXT_FAINT) };
        let resp = ui.icon_button(wid("pin"), pin_r, icon, color, 15.0);
        if resp.hovered {
            hover = Some((PIN_SLOT, pin_r));
        }
        if resp.clicked {
            st.cmd(Command::SetPinned(!pinned));
        }
    }
    // Settings: the gear is lit like a selected tab while its page shows,
    // and a second press goes back to the page it was pressed on. The page
    // has the everyday settings; its last row opens Advanced settings, the
    // window with every setting.
    if gear_r.x > tabs_end + 8.0 {
        if gear_k > 0.0 {
            ui.c.with_alpha(gear_k, |c| c.fill_rrect(gear_r, GEAR / 2.0, Color::white(0.14)));
        }
        let color = Color::lerp(palette::TEXT_FAINT, palette::TEXT, gear_k);
        let resp = ui.icon_button(wid(GEAR_ID), gear_r, Icon::Gear, color, 16.0);
        if resp.hovered {
            hover = Some((GEAR_SLOT, gear_r));
        }
        if resp.clicked {
            if page == PageKind::Settings {
                let back = st.ui.before_settings.take().filter(|p| row.contains(p)).unwrap_or(row[0]);
                st.cmd(Command::SetPage(back));
            } else {
                st.ui.before_settings = Some(page);
                st.cmd(Command::SetPage(PageKind::Settings));
            }
        }
    }

    // Hover labels for tabs and header actions.
    let now = ui.now;
    st.ui.tab_hover = match (hover, st.ui.tab_hover) {
        (Some((i, _)), Some((j, t0))) if i == j => Some((j, t0)),
        (Some((i, _)), _) => Some((i, now)),
        (None, _) => None,
    };
    let (slot, anchor) = hover?;
    let since = now - st.ui.tab_hover.map_or(now, |h| h.1);
    if since < TIP_DELAY + TIP_FADE {
        ui.request_anim();
    }
    let alpha = ((since - TIP_DELAY) / TIP_FADE).clamp(0.0, 1.0) as f32;
    if alpha <= 0.0 {
        return None;
    }
    let text = match row.get(slot) {
        Some(p) => p.title(),
        None if slot == HIDE_SLOT => "Hide island until you hover at the top",
        None if slot == GEAR_SLOT && page == PageKind::Settings => "Close settings",
        None if slot == GEAR_SLOT => "Settings",
        None if st.pinned => "Unpin",
        None => "Keep open",
    };
    Some(Tip { anchor, text, alpha })
}

/// The Oyenza tab's icon: Oyen himself, the Oyenza mark, in his own colours
/// whether the tab is picked or not (`oyen::tab`). His eyes follow the pointer
/// while it is over the tab `row`.
fn draw_oyen_tab(ui: &mut Ui, st: &AppState, row: Rect, tab: Rect) {
    let c = Point::new(tab.x + tab.w.min(TAB_W) / 2.0, row.center().y);
    let look = ui.input.mouse.filter(|m| row.contains(*m)).map(|m| ((m.x - c.x) / (row.w / 2.0)).clamp(-1.0, 1.0));
    let clip = Rect::new(tab.x, tab.y, tab.w.min(TAB_W), tab.h);
    if crate::oyen::tab(ui.c, c, OYEN_TAB_W, clip, (!ui.input.still && !st.saving_effects()).then_some(ui.now), st.ui.oyen_tab, crate::activities::night(st), look) {
        ui.request_anim();
    }
}

/// A tab's label, faded by `alpha` and cut (not ellipsized) at the tab's
/// current right edge while the tab is narrower than its settled width.
fn draw_tab_label(ui: &mut Ui, p: PageKind, tab: Rect, st: &TextStyle, alpha: f32) {
    if alpha <= 0.01 {
        return;
    }
    let lx = tab.x + TAB_LABEL_X;
    let avail = tab.right() - TAB_LABEL_END + 2.0 - lx;
    if avail <= 0.5 {
        return;
    }
    let lw = ui.c.measure(p.tab_label(), st, 200.0).0;
    let cut = avail < lw + 1.0;
    if cut {
        ui.c.clip(Rect::new(lx, tab.y, avail, tab.h));
    }
    ui.c.with_alpha(alpha, |c| c.text(p.tab_label(), Rect::new(lx, tab.y, lw + 2.0, tab.h), st));
    if cut {
        ui.c.unclip();
    }
}

/// A small capsule centred under the hovered tab (kept within the header's width).
fn draw_tip(ui: &mut Ui, header: Rect, tip: &Tip) {
    let scale = ui.c.scale().max(0.5);
    let st = TextStyle::footnote().center();
    let tw = ui.c.measure(tip.text, &st, 300.0).0;
    let w = snap((tw + 2.0 * TIP_PAD).ceil(), scale);
    let x = (tip.anchor.center().x - w / 2.0).clamp(header.x, (header.right() - w).max(header.x));
    let r = Rect::new(snap(x, scale), snap(header.bottom() + 4.0, scale), w, TIP_H);
    ui.c.with_alpha(tip.alpha, |c| {
        c.fill_rrect(r, TIP_RADIUS, TIP_FILL);
        c.text(tip.text, r, &st);
    });
}

/// Label a trailing action without covering the icon or adjacent rows.
fn action_tip(ui: &mut Ui, anchor: Rect, text: &str) {
    let style = TextStyle::caption().center();
    let w = ui.c.measure(text, &style, 220.0).0.ceil() + 2.0 * TIP_PAD;
    let r = Rect::new(anchor.x - w - 4.0, anchor.center().y - TIP_H / 2.0, w, TIP_H);
    ui.c.fill_rrect(r, TIP_RADIUS, TIP_FILL);
    ui.c.text(text, r, &style);
}

/// Shared helper: a centred, dim placeholder message with an icon.
pub fn empty_state(ui: &mut Ui, area: Rect, icon: Icon, title: &str, hint: &str) {
    let c = area.center();
    ui.c.icon(icon, Rect::from_center(Point::new(c.x, c.y - 22.0), 26.0, 26.0), Color::white(0.35));
    ui.c.text(title, Rect::new(area.x, c.y - 4.0, area.w, 20.0), &TextStyle::headline().center());
    ui.c.text(hint, Rect::new(area.x, c.y + 16.0, area.w, 18.0), &TextStyle::footnote().color(palette::TEXT_DIM).center());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::OyenzaLink;
    use poni_core::settings::Settings;
    use poni_core::store::Store;

    fn state() -> AppState {
        AppState::new(Settings::default(), Store::default())
    }

    #[test]
    fn drag_reorders_header_and_navigation_without_changing_page() {
        use PageKind::*;
        let mut st = state();
        let slots = [0.0, 32.0, 64.0].map(|x| Rect::new(x, 0.0, TAB_W, TAB_H));
        let mut input = Input { press_pos: Some(Point::new(78.0, 10.0)), ..Default::default() };
        input.released = Some((wid_n("tab", 2), Point::new(76.0, 10.0)));
        assert_eq!(tab_drag(&input, &slots), None);
        input.released = Some((wid_n("tab", 2), Point::new(13.0, 10.0)));
        let (i, j, _) = tab_drag(&input, &slots).unwrap();
        let row = tabs(&st);
        let old = st.page;
        move_tab(&mut st, row[i], row[j]);
        assert_eq!(st.page, old);
        assert!(st.cmds.iter().any(|c| matches!(c, Command::SaveSettings)));
        let json = serde_json::to_string(&st.settings).unwrap();
        let mut st = AppState::new(serde_json::from_str(&json).unwrap(), Store::default());
        assert_eq!(&tabs(&st)[..3], &[Search, Oyenza, Control]);
        assert_eq!(step_tab(Search, &st, true), Oyenza);
        assert!(Search.tab_index(&st) < Oyenza.tab_index(&st));
        st.settings.hidden_tabs.clear();
        assert!(tabs(&st).contains(&System));
        move_tab(&mut st, Search, Control);
        assert_eq!(&tabs(&st)[..3], &[Oyenza, Control, Search]);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "uses the Windows software renderer"]
    fn header_hide_stays_clear_of_tabs_pin_and_settings() {
        use windows::Win32::Foundation::{HWND, RECT};
        for dpi in [96, 120, 144, 192] {
            let mut gfx = crate::gfx::Gfx::new(dpi as f32, HWND::default()).unwrap().software_only();
            let area = RECT { left: 0, top: 0, right: 900 * dpi / 96, bottom: 52 * dpi / 96 };
            gfx.set_surface(area.right, area.bottom).unwrap();
            let mut st = state();
            st.settings.hidden_tabs.clear();
            for width in [480.0, 620.0, 900.0] {
                let body = Rect::new(0.0, 0.0, width, 52.0);
                for header in [header_rect(body), crate::pill::expanded::header_rect(body)] {
                    let mut last = None;
                    for page in PageKind::ALL {
                        st.page = page;
                        let mut hits = Vec::new();
                        let mut input = Input::default();
                        let mut canvas = gfx.begin(area).unwrap();
                        let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 0.0);
                        draw_header(&mut ui, &mut st, header, page, None);
                        gfx.end().unwrap();
                        let rect = |id| hits.iter().find(|h| h.id == id).unwrap().rect;
                        let hide = rect(wid(HIDE_ID));
                        let pin = rect(wid("pin"));
                        let gear = rect(wid(GEAR_ID));
                        assert!(hide.right() <= pin.x && pin.right() <= gear.x && gear.right() <= header.right());
                        assert!(rect(wid_n("tab", tabs(&st).len() as u64 - 1)).right() < hide.x);
                        assert_eq!(last.get_or_insert(hide), &hide);
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "uses the Windows software renderer"]
    fn header_drag_renders_and_commits_on_release_only() {
        use windows::Win32::Foundation::{HWND, RECT};
        let mut gfx = crate::gfx::Gfx::new(96.0, HWND::default()).unwrap().software_only();
        gfx.set_surface(620, 52).unwrap();
        let area = RECT { left: 0, top: 0, right: 620, bottom: 52 };
        let mut st = state();
        st.page = PageKind::Media;
        let mut input = Input::default();
        let mut hits = Vec::new();
        let id = wid_n("tab", 4);
        for frame in 0..4 {
            if frame == 1 {
                input.press_pos = Some(hits.iter().find(|h: &&crate::ui::Hit| h.id == id).unwrap().rect.center());
                input.down = true;
                input.pressed_id = Some(id);
                input.mouse = Some(Point::new(25.0, 24.0));
            }
            if frame == 2 {
                input.down = false;
                input.pressed_id = None;
                input.released = Some((id, input.mouse.unwrap()));
            }
            hits.clear();
            gfx.request_capture(area);
            let mut canvas = gfx.begin(area).unwrap();
            let body = Rect::new(0.0, 0.0, 620.0, 52.0);
            canvas.fill_rect(body, Color::hex(0x221D26));
            let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, frame as f64);
            draw_header(&mut ui, &mut st, header_rect(body), PageKind::Media, None);
            gfx.end().unwrap();
            let mut pixels = gfx.take_capture();
            assert_eq!(tabs(&st)[0] == PageKind::Media, frame >= 2);
            assert_eq!(st.page, PageKind::Media);
            if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
                for p in pixels.chunks_exact_mut(4) { p.swap(0, 2); }
                crate::png::save_rgba(std::path::Path::new(&dir).join(format!("tabs-{frame}.png")), 620, 52, &pixels).unwrap();
            }
            input.end_frame();
        }
        assert_eq!(st.cmds.iter().filter(|c| matches!(c, Command::SaveSettings)).count(), 1);
    }

    #[test]
    fn legacy_addons_cannot_restore_tabs_or_replace_system() {
        use PageKind::*;
        let mut settings = poni_core::settings::Settings::default();
        for addon in poni_core::addons::ALL {
            settings.set_addon(addon.id, true);
        }
        let mut st = AppState::new(settings, Store::default());
        st.oyenza.pro = Some(true);
        st.recorder = true;
        st.store.recorder_island = true;
        assert_eq!(tabs(&st), [Oyenza, Control, Search, Clipboard, Media, Today, Shelf, Tasks, Focus, Notifications]);
        assert!(st.addons.is_empty());
        for key in ["script", "health", "addons", "ai", "record", "prayer", "stocks", "downloads", "notes", "ielts", "caffeine"] {
            assert_eq!(PageKind::from_key(key), Media);
        }
    }

    #[test]
    fn system_uses_the_tab_switch_even_when_restoring_the_last_page() {
        let store = Store { last_page: "system".into(), ..Store::default() };
        let mut settings = Settings { remember_page: true, ..Settings::default() };
        assert_eq!(AppState::new(settings.clone(), store.clone()).page, PageKind::Oyenza);
        settings.hidden_tabs.clear();
        let mut st = AppState::new(settings, store);
        assert_eq!(st.page, PageKind::System);
        assert!(tabs(&st).contains(&PageKind::System));
        st.settings.hidden_tabs.push("system".into());
        assert!(!tabs(&st).contains(&PageKind::System));
    }

    #[test]
    fn hidden_tabs_leave_the_row_but_not_while_their_page_is_open() {
        use PageKind::*;
        let mut st = state();
        st.settings.hidden_tabs = vec!["today".into(), "tasks".into(), "oyenza".into(), "system".into()];
        st.page = Focus;
        // Home can't be hidden.
        assert_eq!(tabs(&st), [Oyenza, Control, Search, Clipboard, Media, Shelf, Focus, Notifications]);
        assert_eq!(first_tab(&st), Oyenza);
        // Opened from elsewhere (a meeting's notice opens Today): its tab
        // shows while it's open, and stepping on leaves it behind.
        st.page = Today;
        assert_eq!(tabs(&st), [Oyenza, Control, Search, Clipboard, Media, Today, Shelf, Focus, Notifications]);
        st.page = step_tab(Today, &st, true);
        assert_eq!(st.page, Shelf);
        assert!(!tabs(&st).contains(&Today));
        // Every one of them hidden: the island opens on Oyenza.
        st.settings.hidden_tabs = PageKind::HIDEABLE.iter().map(|p| p.key().to_string()).collect();
        st.page = Oyenza;
        assert_eq!(tabs(&st), [Oyenza]);
        assert_eq!(first_tab(&st), Oyenza);
        // A start on a hidden page opens on the first tab instead.
        let mut settings = poni_core::settings::Settings::default();
        settings.start_page = "today".into();
        settings.remember_page = false;
        settings.hidden_tabs = vec!["media".into(), "today".into()];
        assert_eq!(AppState::new(settings, Store::default()).page, Oyenza);
    }

    #[test]
    fn settings_has_the_gear_not_a_tab() {
        let mut st = state();
        assert!(!tabs(&st).contains(&PageKind::Settings));
        assert!(tabs(&st).contains(&PageKind::Oyenza), "signed out it's where to sign in");
        st.oyenza.link = OyenzaLink::Connected { account: "a•••@example.com".into() };
        let row = tabs(&st);
        assert!(row.contains(&PageKind::Oyenza) && !row.contains(&PageKind::Settings));
        // Stepping through the tabs never lands on Settings.
        let mut p = PageKind::Media;
        for _ in 0..2 * PageKind::ALL.len() {
            p = step_tab(p, &st, true);
            assert!(p.tabbed(), "stepped onto {p:?}");
        }
    }

    #[test]
    fn settings_keeps_its_key_and_slides_in_from_the_right() {
        assert_eq!(PageKind::from_key("settings"), PageKind::Settings);
        let st = state();
        assert!(PageKind::ALL.iter().all(|p| p.tab_index(&st) <= PageKind::Settings.tab_index(&st)));
    }

    #[test]
    fn notifications_and_home_fit_the_window() {
        let mut st = state();
        // Notifications with as many apps as it lists.
        for i in 0..poni_core::notifications::MAX_APPS {
            st.settings.notifications.remember(&format!("App.{i}"), &format!("App {i}"));
        }
        assert!(content_height(PageKind::Notifications, &st) <= content_height(PageKind::System, &st));
        // Signed out, Oyenza's sign-in is as tall as its code, so starting to
        // sign in doesn't move the island.
        st.oyenza.link = OyenzaLink::Off;
        let signed_out = content_height(PageKind::Oyenza, &st);
        st.oyenza.link = OyenzaLink::Connecting { code: "ABCD-EFGH".into(), url: String::new(), until: 600.0 };
        assert_eq!(signed_out, content_height(PageKind::Oyenza, &st));
    }

    #[test]
    fn notifications_is_on_wherever_the_copy_can_read_them_until_switched_off() {
        // The download can't read other apps' notifications: the tab explains how to enable listening.
        let mut st = state();
        assert!(!st.notifications_on() && tabs(&st).contains(&PageKind::Notifications));
        assert_eq!(hideable_tabs(&st), &PageKind::HIDEABLE);
        // The Store copy: on for everyone, without an add-on to switch on.
        st.notify_can = true;
        assert!(st.notifications_on() && tabs(&st).contains(&PageKind::Notifications));
        assert_eq!(hideable_tabs(&st).last(), Some(&PageKind::Notifications));
        // Its chip in Settings' tabs row switches it off, tab and all, even
        // while its page is open.
        st.settings.hidden_tabs = vec!["notifications".into()];
        st.page = PageKind::Notifications;
        assert!(!st.notifications_on() && !tabs(&st).contains(&PageKind::Notifications));
        assert_eq!(first_tab(&st), PageKind::Oyenza);
    }

    #[test]
    fn today_shows_local_tiles_when_offline_or_agenda_is_unavailable() {
        use crate::state::AgendaState;
        let mut st = state();
        // With no account, Today shows local system statistics.
        assert!(today::shows_tiles(&st));
        st.oyenza.link = OyenzaLink::Connected { account: "a•••@example.com".into() };
        assert!(!today::shows_tiles(&st), "getting the day");
        st.oyenza.agenda_state = AgendaState::Unavailable;
        assert!(today::shows_tiles(&st));
        // The day for today, Calendar switched on: the day, and a look at the next minute.
        let today = st.day_key();
        st.oyenza.agenda = Some(poni_core::agenda::sample(&today, 600));
        st.oyenza.agenda_state = AgendaState::Ready;
        assert!(!today::shows_tiles(&st));
        assert!(today::next_wake(&st).is_some_and(|t| t > st.now && t <= st.now + 60.0));
    }

    #[test]
    fn settings_never_makes_the_window_taller() {
        // The window fits the tallest page; System is always 256 DIPs (Settings
        // has three rows of switches since Clipboard history left).
        let mut st = state();
        assert!(content_height(PageKind::Settings, &st) <= content_height(PageKind::System, &st));
        // Nor its new version's row, nor the Update sheet in its place.
        let rel = poni_core::update::Release {
            version: "9.9.9".into(),
            headline: "Something new".into(),
            name: "Oyenza-Studio-9.9.9-Setup.exe".into(),
            size: 42,
            sha256: "0".repeat(64),
        };
        st.update.offer = Some(rel);
        let row = content_height(PageKind::Settings, &st);
        st.update.sheet = true;
        let sheet = content_height(PageKind::Settings, &st);
        assert!(row <= content_height(PageKind::System, &st) && sheet <= row, "{row} {sheet}");
    }
}
