//! The Settings window's content: every setting Oyenza Studio has, in a
//! sidebar of sections (General, Appearance, Island, Music and lyrics,
//! Pop-ups, Tabs, Focus, Notifications, About), called
//! Advanced settings. The last row of the island's Settings page (behind
//! the gear) and the menu's Advanced settings… open it, in a window of its
//! own: on Windows a borderless one (`settings_host.rs`), on the Mac a real
//! window with the system's title bar (`mac/settings_host.rs`). Both draw
//! this [`View`].
//!
//! It draws with the island's widgets ([`Ui`], the Settings page's switch
//! and picker) on the same [`AppState`], and changes settings the way the
//! island's pages do: `Command::SaveSettings` after a change, which the app
//! applies as a menu change is. Each section is a list of [`Block`]s, most
//! of them groups of rows ([`Item`]: a label, a dim line under it, and a
//! switch, a picker, a stepper or a button), laid out from the top; a click
//! comes back as an [`Act`] on the row's [`Key`] ([`apply`]).
//!
//! It follows the system's light or dark mode: the window's own surfaces in
//! [`Surfaces`], and everything on them through the Glass look of that mode,
//! which turns the island's white ink dark on the light window.

use crate::commands::Command;
use crate::gfx::{Canvas, Image, ImageData, TextStyle, Weight};
use crate::icons::Icon;
use crate::pages::settings::picker_width;
use crate::pages::PageKind;
use crate::pill::status;
use crate::state::AppState;
use crate::ui::{wid, wid_n, CursorKind, Hit, Input, MouseButton, PillStyle, Ui, PILL_GAP, PILL_SMALL};
use crate::version::VERSION;
use poni_core::caffeine;
use poni_core::geom::{palette, Color, Point, Rect};
use poni_core::settings::{AuraColor, GlowColor, GlowStyle, IdleStyle, MonitorChoice, PrayerFollow, PrayerSound, Theme};
use std::cell::RefCell;
use std::collections::HashMap;

/// The card, in DIPs. Windows' window gives it room for its shadow and is
/// less tall on a short screen (the content scrolls).
pub const CARD_W: f32 = 840.0;
pub const CARD_H: f32 = 980.0;
/// Its corners when the window draws its own (Windows).
const RADIUS: f32 = 14.0;
const SIDEBAR_W: f32 = 220.0;
/// The content column: its left and right padding, and where it starts.
const PAD: f32 = 28.0;
const TITLE_Y: f32 = 22.0;
const TITLE_H: f32 = 30.0;
const CONTENT_Y: f32 = 70.0;
/// Sidebar rows.
const NAV_Y: f32 = 64.0;
const NAV_H: f32 = 32.0;
const NAV_GAP: f32 = 2.0;
const NAV_TILE: f32 = 22.0;
/// Rows: one line, or a label over a dim line.
const ROW_H: f32 = 40.0;
const ROW_H_SUB: f32 = 52.0;
const ROW_PAD: f32 = 14.0;
const GROUP_TITLE_H: f32 = 24.0;
const GROUP_GAP: f32 = 18.0;
const GROUP_R: f32 = 10.0;
const SWITCH_W: f32 = 30.0;
const SWITCH_H: f32 = 18.0;
const PICKER_H: f32 = 26.0;
/// The picker's and the switch's insides, as the island's Settings page has them.
const SEG_INSET: f32 = 2.0;
const SEG_PAD: f32 = 11.0;
const STEP_BTN: f32 = 26.0;
const STEP_VALUE_W: f32 = 84.0;
/// The Appearance section's theme cards: three to a row, each a column of
/// the content wide, so the rows end where the groups under them do.
const THEME_COLS: usize = 3;
const THEME_CARD_H: f32 = 120.0;
const THEME_PREVIEW_H: f32 = 50.0;
const THEME_GAP: f32 = 12.0;
/// A card's line of words wraps at this measure, not at the card's width:
/// here the longer lines break into two fuller ones, where the whole width
/// leaves one word alone on the second.
const THEME_LINE_W: f32 = 108.0;
/// On the cards' little screens, Pill's capsule floats this far below the
/// top edge.
const THEME_FLOAT: f32 = 7.0;
/// Diorama's picture floats nearer the edge: it is drawn at its own size,
/// pixel for pixel, and is taller than the little capsules beside it.
const DIORAMA_FLOAT: f32 = 3.0;
/// The card's picture is the place on a shorter pane than the resting
/// pill's (`studio_diorama::LONG`), so it fits the little screen at its own
/// size: the house, the clock, the fence and the tree.
const DIORAMA_CARD_W: f32 = 120.0;
/// The Diorama card shows the theme's own picture as it rests on the real
/// screen: this moment of it, a morning at the 10:08 the other cards' clocks
/// say, the glass ball on the house.
const DIORAMA_MOMENT: studio_diorama::Moment = studio_diorama::Moment {
    minute: 608.0,
    sunrise: 360.0,
    sunset: 1080.0,
    day: 9817,
    lens: 0.0,
    clock: Some(studio_diorama::Clock { hour: 10, minute: 8, h24: true }),
    badge: None,
    dark: None,
};
/// A wheel notch scrolls this far.
pub const WHEEL_STEP: f32 = 48.0;

/// The window's own surfaces, painted as they are; text and widgets on
/// them go through the look of the same mode.
#[derive(Clone, Copy, Debug)]
pub struct Surfaces {
    pub ground: Color,
    sidebar: Color,
    group: Color,
    group_hover: Color,
    group_press: Color,
}

const DARK: Surfaces = Surfaces {
    ground: Color::hex(0x1C1C1E),
    sidebar: Color::hex(0x242426),
    group: Color::hex(0x2C2C2E),
    group_hover: Color::hex(0x333336),
    group_press: Color::hex(0x3A3A3D),
};
const LIGHT: Surfaces = Surfaces {
    ground: Color::hex(0xF2F2F7),
    sidebar: Color::hex(0xE6E6EB),
    group: Color::hex(0xFFFFFF),
    group_hover: Color::hex(0xF7F7F9),
    group_press: Color::hex(0xEDEDF1),
};

pub fn surfaces(light: bool) -> Surfaces {
    if light {
        LIGHT
    } else {
        DARK
    }
}

/// Lines and edges, in the look's ink.
const RULE: Color = Color::white(0.08);
const EDGE: Color = Color::white(0.10);
/// Behind the theme cards' little screens.
const WALLPAPER: Color = Color::hex(0x3B4A7A);

/// The window's sections, in the sidebar's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Appearance,
    Island,
    Taskbar,
    Shortcuts,
    Performance,
    Backup,
    Music,
    Popups,
    Tabs,
    Focus,
    Prayer,
    Caffeine,
    Ai,
    Notifications,
    About,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::General,
        Section::Appearance,
        Section::Island,
        Section::Taskbar,
        Section::Shortcuts,
        Section::Performance,
        Section::Backup,
        Section::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Appearance => "Appearance",
            Section::Island => "Island",
            Section::Taskbar => "Taskbar",
            Section::Shortcuts => "Shortcuts",
            Section::Performance => "Performance",
            Section::Backup => "Backup & Restore",
            Section::Music => "Music and lyrics",
            Section::Popups => "Pop-ups",
            Section::Tabs => "Tabs",
            Section::Focus => "Focus",
            Section::Prayer => "Prayer times",
            Section::Caffeine => "Caffeine",
            Section::Ai => "AI usage",
            Section::Notifications => "Notifications",
            Section::About => "About",
        }
    }

    /// For the self-test's file names.
    pub fn key(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Appearance => "appearance",
            Section::Island => "island",
            Section::Taskbar => "taskbar",
            Section::Shortcuts => "shortcuts",
            Section::Performance => "performance",
            Section::Backup => "backup",
            Section::Music => "music",
            Section::Popups => "popups",
            Section::Tabs => "tabs",
            Section::Focus => "focus",
            Section::Prayer => "prayer",
            Section::Caffeine => "caffeine",
            Section::Ai => "ai",
            Section::Notifications => "notifications",
            Section::About => "about",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Gear,
            Section::Appearance => Icon::Eye,
            Section::Island => Icon::AppWindow,
            Section::Taskbar => Icon::Windows,
            Section::Shortcuts => Icon::Bolt,
            Section::Performance => Icon::Battery,
            Section::Backup => Icon::Folder,
            Section::Music => Icon::Music,
            Section::Popups => Icon::Volume,
            Section::Tabs => Icon::App,
            Section::Focus => Icon::Timer,
            Section::Prayer => Icon::Moon,
            Section::Caffeine => Icon::Coffee,
            Section::Ai => Icon::Ai,
            Section::Notifications => Icon::Bell,
            Section::About => Icon::Gear,
        }
    }

    /// The colour of its tile in the sidebar.
    fn tint(self) -> Color {
        match self {
            Section::General => Color::hex(0x8E8E93),
            Section::Appearance => Color::hex(0x5E5CE6),
            Section::Island => palette::BLUE,
            Section::Taskbar => palette::BLUE,
            Section::Shortcuts => palette::PURPLE,
            Section::Performance => palette::GREEN,
            Section::Backup => palette::ORANGE,
            Section::Music => palette::PINK,
            Section::Popups => palette::CYAN,
            Section::Tabs => palette::GREEN,
            Section::Focus => palette::ORANGE,
            Section::Prayer => Color::hex(0x30B0A0),
            Section::Caffeine => Color::hex(0xA2845E),
            Section::Ai => palette::PURPLE,
            Section::Notifications => palette::ORANGE,
            Section::About => Color::hex(0x8E8E93),
        }
    }

    /// Prayer times and Caffeine have a section only while their add-ons are
    /// on, AI usage only with Studio Pro.
    pub fn shown(self, st: &AppState) -> bool {
        match self {
            Section::Taskbar => true,
            Section::Prayer => st.prayer_on(),
            Section::Caffeine => st.caffeine_on(),
            Section::Ai => st.ai_usage_on(),
            Section::Notifications => true,
            _ => true,
        }
    }
}

/// The sections the sidebar lists now.
pub fn sections(st: &AppState) -> Vec<Section> {
    Section::ALL.into_iter().filter(|s| s.shown(st)).collect()
}

// ---------------------------------------------------------------- rows

/// What a row changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Autostart,
    Sounds,
    Clock24,
    SystemHistory,
    CheckUpdates,
    DownloadUpdates,
    IdleLook,
    AppFont,
    FontPackage,
    /// The edge light (fork).
    Glow,
    GlowColor,
    AuraPalette,
    AuraRgb,
    GlowWidth,
    GlowSpeed,
    GameDetect,
    AutoPowerSaving,
    Dock,
    DockEdge,
    DockMonitors,
    DockAutoHide,
    DockMonitorApps,
    DockApps,
    DockSyncPins,
    DockFloating,
    DockWidth,
    DockZoom,
    DockSpeed,
    DockAlign,
    DockHideFullscreen,
    DockReplaceWindows,
    DockTray,
    DockBadges,
    DockDesktop,
    DockDesktopLine,
    DockMic,
    DockNetwork,
    DockNetSpeed,
    DockQuick,
    DockBattery,
    DockLanguage,
    DockStartLogo,
    DockWheelVolume,
    DockIconScale,
    DockOpacity,
    DockGlass,
    DockFollowTheme,
    DockReserve,
    DockPreviews,
    DockNumberKeys,
    WinV,
    AltTab,
    DockStart,
    DockSearch,
    DockSound,
    DockClock,
    DockHeight,
    DockSize,
    DockGap,
    HoverDelay,
    CloseDelay,
    Width,
    Display,
    Fullscreen,
    GameStats,
    GameFps, GameGpu, GameTemp, GameCpu, GameCpuTemp, GameRam,
    Lyrics,
    Pronunciation,
    MediaActivity,
    LyricsOffset,
    HudVolume,
    HudPower,
    HudBluetooth,
    RememberPage,
    StartPage,
    Tab(PageKind),
    FocusMin,
    ShortBreak,
    LongBreak,
    LongEvery,
    AutoBreaks,
    AutoFocus,
    PrayerSound,
    PrayerCountdown,
    PrayerPause,
    PrayerFollow,
    PrayerCalendar,
    CaffeineBedtime,
    CaffeineHalfLife,
    CaffeineBedLimit,
    CaffeineDayLimit,
    CaffeineRemind,
    AiNotices,
    AiNear,
    ExportSettings,
    RestoreSettings,
    SettingsFile,
    DataFolder,
    ReleaseNotes,
    LyricsCredit,
}

/// A row's control, at its right end.
#[derive(Clone, Debug, PartialEq)]
pub enum Ctl {
    /// `None` = not known yet (Start with Windows until it's read): dimmed.
    Switch(Option<bool>),
    /// A picker; `None` = none of its choices (a value typed into the file).
    Choice(Vec<&'static str>, Option<usize>),
    /// − and + around the value.
    Stepper(String),
    /// A button with this label.
    Button(&'static str),
    Rgb([u8; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: Key,
    pub label: String,
    pub sub: Option<String>,
    pub ctl: Ctl,
}

fn item(key: Key, label: &str, sub: Option<&str>, ctl: Ctl) -> Item {
    Item { key, label: label.to_string(), sub: sub.map(str::to_string), ctl }
}

fn switch(key: Key, label: &str, sub: Option<&str>, on: bool) -> Item {
    item(key, label, sub, Ctl::Switch(Some(on)))
}

/// A section's content, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Rows on one card, with a caption above it.
    Group(Option<&'static str>, Vec<Item>),
    /// This copy's version, Check now, and a new version when there is one.
    Version,
    /// The themes as cards with a small picture of each.
    Themes,
    /// The Oyenza account row (the island's Settings page has the same).
    Notifications,
    /// A dim line of text.
    Note(&'static str),
}

/// What a click on a row's control did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Toggle,
    Pick(usize),
    Step(i32),
    Press,
    Rgb([u8; 3]),
}

const GLOW_STYLES: [(GlowStyle, &str); 7] = [
    (GlowStyle::Off, "Off"),
    (GlowStyle::Soft, "Breathe"),
    (GlowStyle::Steady, "Steady"),
    (GlowStyle::Chase, "Comet"),
    (GlowStyle::Orbit, "Orbit"),
    (GlowStyle::Rainbow, "Rainbow"),
    (GlowStyle::Aura, "Aura"),
];
const AURA_COLORS: [(AuraColor, &str); 5] = [
    (AuraColor::Theme, "Theme"),
    (AuraColor::Neon, "Neon"),
    (AuraColor::Sunset, "Sunset"),
    (AuraColor::Lagoon, "Lagoon"),
    (AuraColor::Custom, "Custom"),
];

/// How long the pointer rests on the island before it opens (ms).
const HOVER: [(u32, &str); 3] = [(120, "Quick"), (220, "Normal"), (450, "Slow")];
/// How long it stays open after the pointer leaves (ms).
const CLOSE: [(u32, &str); 3] = [(0, "At once"), (400, "Short"), (1000, "Long")];
const DISPLAYS: [(MonitorChoice, &str); 2] = [(MonitorChoice::Primary, "Main display"), (MonitorChoice::Cursor, "Under the pointer")];
const FULLSCREEN: [(bool, &str); 2] = [(true, "Hide"), (false, "Stay on top")];
const SOUNDS: [(PrayerSound, &str); 3] = [(PrayerSound::Adzan, "Adzan"), (PrayerSound::Tone, "Tone"), (PrayerSound::Silent, "Silent")];
/// Whose times and Hijri dates (the Prayer page's place picker has the same).
const FOLLOWS: [(PrayerFollow, &str); 2] = [(PrayerFollow::Kemenag, "Kemenag"), (PrayerFollow::Muhammadiyah, "Muhammadiyah (KHGT)")];
pub(crate) const THEMES: [(Theme, &str, &str); 10] = [
    (Theme::Classic, "Classic", "A black island at the top edge"),
    (Theme::Oyen, "Oyen", "Oyen lives in the island"),
    (Theme::Glass, "Glass", "Frosted glass over your screen"),
    (Theme::Pill, "Pill", "Floats just below the top edge"),
    (Theme::Diorama, "Diorama", "A little place that keeps your day"),
    (Theme::Minimal, "Minimal", "Quiet graphite, easy on the eyes"),
    (Theme::Sakura, "Sakura", "Cherry petals falling over rosewood"),
    (Theme::Noel, "Noel", "Snow falling over winter green"),
    (Theme::Kuromi, "Kuromi", "Pink hearts on a violet night"),
    (Theme::Honey, "Honey", "Oyen the bee on black and gold"),
];
const AUTOSTART: (&str, &str) = ("Start with Windows", "Opens Oyenza Studio when you sign in");
const WIDTH_STEP: f32 = 20.0;
const OFFSET_STEP: i32 = 100;
/// Caffeine's Left at bedtime and Day limit rows: the least, the most and
/// the step between (mg).
const BED_LIMIT_MG: (i32, i32, i32) = (10, 80, 5);
const DAY_LIMIT_MG: (i32, i32, i32) = (100, 1000, 50);
/// Its Bedtime row goes by quarter hours.
const BEDTIME_STEP: i32 = 15;

fn chosen<T: PartialEq>(list: &[(T, &str)], v: T) -> Option<usize> {
    list.iter().position(|(x, _)| *x == v)
}

fn names<T>(list: &[(T, &'static str)]) -> Vec<&'static str> {
    list.iter().map(|(_, n)| *n).collect()
}

/// The preset nearest to `ms` (a hand-edited file's value lands on one).
fn nearest(list: &[(u32, &str)], ms: u32) -> Option<usize> {
    list.iter().enumerate().min_by_key(|(_, (v, _))| v.abs_diff(ms)).map(|(i, _)| i)
}

fn idle_name(s: IdleStyle, theme: Theme) -> &'static str {
    match s {
        IdleStyle::Clock => "Clock",
        IdleStyle::Eyes if theme == Theme::Oyen => "Oyen",
        IdleStyle::Eyes => "Eyes",
        IdleStyle::Minimal => "Minimal",
        IdleStyle::Hidden => "Hidden",
        IdleStyle::Status => "Status",
    }
}

/// The island can open on any visible tab.
fn start_pages(st: &AppState) -> Vec<PageKind> {
    crate::pages::tabs(st)
}

fn minutes(m: u32) -> String {
    format!("{m} min")
}

/// A half-life as Caffeine's row shows it: "5 h", "2.5 h".
fn half_life_text(h: f32) -> String {
    if h.fract() == 0.0 {
        format!("{h:.0} h")
    } else {
        format!("{h:.1} h")
    }
}

/// The lyrics' shift as people say it.
fn offset_text(ms: i32) -> String {
    match ms {
        0 => "On time".into(),
        _ => format!("{}{:.1} s", if ms > 0 { "−" } else { "+" }, ms.unsigned_abs() as f32 / 1000.0),
    }
}

/// What `section` shows for `st`.
pub fn blocks(section: Section, st: &AppState) -> Vec<Block> {
    let s = &st.settings;
    match section {
        Section::General => {
            let rows = vec![
                item(Key::Autostart, AUTOSTART.0, Some(AUTOSTART.1), Ctl::Switch(st.ui.autostart)),
                switch(Key::Sounds, "Sounds", Some("A soft sound for timers, drops and reminders"), s.sounds),
                switch(Key::Clock24, "24-hour clock", None, s.use_24h),
            ];
            let mut content = vec![Block::Version, Block::Group(None, rows)];
            for group in [Section::Music, Section::Popups, Section::Focus, Section::Notifications] {
                content.extend(blocks(group, st));
            }
            content
        }
        Section::Appearance => {
            let looks = status::looks(s.theme);
            let look_names = looks.iter().map(|l| idle_name(*l, s.theme)).collect();
            let shown = status::shown(s.theme, s.idle_style);
            let mut lights = vec![item(Key::Glow, "Border light", None, Ctl::Choice(names(&GLOW_STYLES), chosen(&GLOW_STYLES, s.glow)))];
            if s.glow == GlowStyle::Aura {
                let hint = match s.aura_color {
                    AuraColor::Theme => "Follows the island theme",
                    AuraColor::Neon => "Red, blue and violet",
                    AuraColor::Sunset => "Yellow, orange and red",
                    AuraColor::Lagoon => "Mint, cyan and blue",
                    AuraColor::Custom => "Mix your own colour below",
                };
                lights.push(item(Key::AuraPalette, "Aura palette", Some(hint), Ctl::Choice(names(&AURA_COLORS), chosen(&AURA_COLORS, s.aura_color))));
                if s.aura_color == AuraColor::Custom {
                    lights.push(item(Key::AuraRgb, "Custom colour", None, Ctl::Rgb(s.aura_rgb)));
                }
            } else {
                lights.push(item(Key::GlowColor, "Light colour", None, Ctl::Choice(
                    GlowColor::ALL.iter().map(|c| c.name()).collect(),
                    GlowColor::ALL.iter().position(|c| *c == s.glow_color),
                )));
            }
            use poni_core::settings::{GlowSpeed, GlowWidth};
            let (size, widths) = if s.glow == GlowStyle::Aura {
                ("Aura spread", [(GlowWidth::Thin, "Soft"), (GlowWidth::Normal, "Wide"), (GlowWidth::Bold, "Extra wide")])
            } else {
                ("Line thickness", [(GlowWidth::Thin, "Thin"), (GlowWidth::Normal, "Normal"), (GlowWidth::Bold, "Bold")])
            };
            let speeds = [(GlowSpeed::Slow, "Slow"), (GlowSpeed::Normal, "Normal"), (GlowSpeed::Fast, "Fast")];
            lights.push(item(Key::GlowWidth, size, None, Ctl::Choice(names(&widths), chosen(&widths, s.glow_width))));
            lights.push(item(Key::GlowSpeed, "Speed", Some("For moving lights"), Ctl::Choice(names(&speeds), chosen(&speeds, s.glow_speed))));
            use crate::fonts::Status;
            let hint = match st.ui.font_status {
                Status::Loading => "Loading font… Using Outfit for now",
                Status::Failed => "Font unavailable. Using Outfit",
                _ => "A kitten in the sun  ·  10:08  ·  26°",
            };
            let mut appearance = vec![item(Key::AppFont, "App font", Some(hint), Ctl::Stepper(crate::fonts::choice(&s.app_font, 0).into()))];
            let pack = match st.ui.font_status {
                Status::Ready => Some(("Available offline", "Remove")),
                Status::RemoveFailed => Some(("Could not remove local files", "Remove")),
                Status::Failed => Some(("Check your connection", "Retry")),
                _ => None,
            };
            if let Some((hint, action)) = pack {
                appearance.push(item(Key::FontPackage, "Font files", Some(hint), Ctl::Button(action)));
            }
            appearance.push(item(Key::IdleLook, "Idle look", None, Ctl::Choice(look_names, looks.iter().position(|l| *l == shown))));
            vec![
                Block::Themes,
                Block::Group(None, appearance),
                Block::Group(Some("Edge light"), lights),
            ]
        }
        Section::Island => {
            let mut shows = Vec::new();
            shows.push(item(Key::Display, "Display", Some("The screen the island hangs on"), Ctl::Choice(names(&DISPLAYS), chosen(&DISPLAYS, s.monitor))));
            shows.push(item(Key::Fullscreen, "In full-screen apps", Some("Games and videos that fill the screen"), Ctl::Choice(names(&FULLSCREEN), chosen(&FULLSCREEN, s.hide_in_fullscreen))));
            shows.push(switch(Key::GameStats, "Game overlay", Some("Choose the readings shown over games"), s.game_stats));
            if s.game_stats {
                shows.extend([
                    switch(Key::GameFps, "Frame rate", None, s.game_fps),
                    switch(Key::GameGpu, "GPU usage", None, s.game_gpu),
                    switch(Key::GameTemp, "GPU temperature", None, s.game_temp),
                    switch(Key::GameCpu, "CPU usage", None, s.game_cpu),
                    switch(Key::GameCpuTemp, "CPU temperature", Some("ACPI thermal zone estimate, when available"), s.game_cpu_temp),
                    switch(Key::GameRam, "Memory usage", None, s.game_ram),
                ]);
            }
            shows.push(item(
                Key::GameDetect,
                "Game detection",
                Some("Normal detects game engines, libraries and games known to Windows; Any also accepts unknown fullscreen apps"),
                Ctl::Choice(
                    vec!["Strict", "Normal", "Any full-screen app"],
                    Some(match s.game_detect {
                        poni_core::settings::GameDetect::Strict => 0,
                        poni_core::settings::GameDetect::Normal => 1,
                        poni_core::settings::GameDetect::Any => 2,
                    }),
                ),
            ));
            let mut content = vec![
                Block::Group(
                    Some("Opening and closing"),
                    vec![
                        item(Key::HoverDelay, "Opens after", Some("How long the pointer rests on the island first"), Ctl::Choice(names(&HOVER), nearest(&HOVER, s.hover_delay_ms))),
                        item(Key::CloseDelay, "Closes", Some("Once the pointer leaves the open island"), Ctl::Choice(names(&CLOSE), nearest(&CLOSE, s.collapse_delay_ms))),
                        item(Key::Width, "Width when open", Some("Wider gives the pages more room"), Ctl::Stepper(format!("{:.0}", s.expanded_width))),
                    ],
                ),
                Block::Group(Some("Where it shows"), shows),
            ];
            content.extend(blocks(Section::Tabs, st));
            content
        }
        Section::Performance => {
            let mut rows = vec![switch(Key::AutoPowerSaving, "Automatic power saving", Some("Reduce effects on battery and during games"), s.auto_power_saving)];
            if s.system_on() {
                rows.push(switch(Key::SystemHistory, "Keep System page history", Some("Keep chart history while the System page is closed"), s.system_history));
            }
            vec![Block::Group(None, rows)]
        }
        Section::Shortcuts => {
            let d = &s.dock_options;
            vec![
                Block::Group(Some("Shortcuts"), vec![
                    switch(Key::WinV, "Win + V", Some("Open Windows clipboard history on the island"), d.win_v),
                    switch(Key::AltTab, "Alt + Tab", Some("Live window switcher · type to filter · Del to close"), d.alt_tab),
                    switch(Key::DockNumberKeys, "Win + 1 to 9", None, d.number_keys),
                ]),
            ]
        }
        Section::Backup => vec![
            Block::Group(Some("Settings and pinned apps"), vec![
                item(Key::ExportSettings, "Export settings", Some("Choose a name and location for your JSON backup"), Ctl::Button("Export")),
                item(Key::RestoreSettings, "Import settings", Some("Back up current settings before restoring a trusted JSON file"), Ctl::Button("Import")),
            ]),
            Block::Note("Includes pinned app paths and folder names. Keep your backup private."),
            Block::Note("Accounts, clipboard, notification history and personal content stay on this PC."),
        ],
        Section::Taskbar => {
            use poni_core::settings::{DockApps, DockEdge, DockHide, DockMonitors, DockTray, DockStartLogo, DockSpeed, DockAlign};
            let d = &s.dock_options;
            vec![
                Block::Group(Some("Taskbar"), vec![
                    switch(Key::Dock, "Enable dock", Some("Pinned and running apps"), s.dock),
                    switch(Key::DockReplaceWindows, "Replace Windows taskbar", Some("Restores Windows taskbar when the dock closes"), d.replace_windows),
                    item(Key::DockMonitors, "Screens", None, Ctl::Choice(vec!["All", "Primary", "Island"], Some(match d.monitors { DockMonitors::All => 0, DockMonitors::Primary => 1, DockMonitors::Island => 2 }))),
                    switch(Key::DockMonitorApps, "Only apps on this screen", None, d.monitor_apps),
                ]),
                Block::Group(Some("Position & visibility"), vec![
                    item(Key::DockEdge, "Position", None, Ctl::Choice(vec!["Auto", "Bottom", "Top", "Left", "Right"], Some(match d.edge { DockEdge::Auto => 0, DockEdge::Bottom => 1, DockEdge::Top => 2, DockEdge::Left => 3, DockEdge::Right => 4 }))),
                    item(Key::DockAlign, "Vertical alignment", None, Ctl::Choice(vec!["Start", "Centre"], Some(match d.vertical_align { DockAlign::Start => 0, DockAlign::Centre => 1 }))),
                    item(Key::DockAutoHide, "Auto-hide", Some("Always visible on the desktop"), Ctl::Choice(vec!["Never", "Maximized"], Some(match d.hide { DockHide::Never => 0, DockHide::Maximized => 1 }))),
                    switch(Key::DockHideFullscreen, "Hide in fullscreen", Some("Keep the taskbar hidden even at the screen edge"), d.hide_fullscreen),
                    switch(Key::DockReserve, "Reserve screen space", Some("When replacing Windows taskbar and auto-hide is off"), d.reserve_space),
                ]),
                Block::Group(Some("Layout & size"), vec![
                    switch(Key::DockFloating, "Floating", None, d.floating),
                    switch(Key::DockWidth, "Full width", None, d.full_width),
                    item(Key::DockHeight, "Taskbar height", Some("Thickness on vertical edges"), Ctl::Stepper(if d.height == 0 { "Auto".into() } else { d.height.to_string() })),
                    item(Key::DockSize, "Icon size", None, Ctl::Stepper(format!("{}", d.size))),
                    item(Key::DockGap, "Screen gap", None, Ctl::Stepper(format!("{}", d.gap))),
                    item(Key::DockIconScale, "Icon scale", None, Ctl::Stepper(format!("{}%", d.icon_scale))),
                ]),
                Block::Group(Some("Appearance & motion"), vec![
                    switch(Key::DockGlass, "Glass blur", Some("Windows compositor backdrop"), d.glass_blur),
                    item(Key::DockOpacity, "Opacity", None, Ctl::Stepper(format!("{}%", d.opacity))),
                    switch(Key::DockFollowTheme, "Follow island theme", Some("Sync accent and Glass with Start and taskbar"), d.follow_theme),
                    switch(Key::DockZoom, "Magnify icons", None, d.zoom),
                    item(Key::DockSpeed, "Animation speed", None, Ctl::Choice(vec!["Slow", "Normal", "Fast"], Some(match d.speed { DockSpeed::Slow => 0, DockSpeed::Normal => 1, DockSpeed::Fast => 2 }))),
                ]),
                Block::Group(Some("Apps & windows"), vec![
                    switch(Key::DockSyncPins, "Sync Windows pins", Some("Import and follow Explorer taskbar pins"), d.sync_windows_pins),
                    item(Key::DockApps, "Apps", None, Ctl::Choice(vec!["All", "Pinned", "Running"], Some(match d.apps { DockApps::All => 0, DockApps::Pinned => 1, DockApps::Running => 2 }))),
                    switch(Key::DockPreviews, "Live window previews", None, d.previews),
                    switch(Key::DockBadges, "Notification badges", None, d.badges),
                ]),
                Block::Group(Some("Start & search"), vec![
                    switch(Key::DockStart, "Start", None, d.start),
                    item(Key::DockStartLogo, "Start logo", None, Ctl::Choice(vec!["Oyen", "Accent", "White", "Windows"], Some(if d.start_cat { 0 } else { match d.start_logo { DockStartLogo::Accent => 1, DockStartLogo::White => 2, DockStartLogo::Windows => 3 } }))),
                    switch(Key::DockSearch, "Search", Some("Opens search on the island"), d.search),
                ]),
                Block::Group(Some("System tray & sound"), vec![
                    item(Key::DockTray, "Tray icons", None, Ctl::Choice(vec!["Off", "Primary", "All"], Some(match d.tray { DockTray::None => 0, DockTray::Primary => 1, DockTray::All => 2 }))),
                    switch(Key::DockSound, "Volume", Some("Opens Control on the island"), d.sound),
                    switch(Key::DockWheelVolume, "Wheel changes volume", None, d.wheel_volume),
                ]),
            ]
        }
        Section::Music => vec![
            Block::Group(
                Some("Lyrics"),
                vec![
                    switch(Key::Lyrics, "Synced lyrics", Some("Lyrics move with the song, from LRCLIB"), s.lyrics),
                    switch(Key::Pronunciation, "Lyrics pronunciation", Some("Pinyin and Korean under the lines"), s.lyrics_pronunciation),
                    item(Key::LyricsOffset, "Timing", Some("Shift every line earlier or later"), Ctl::Stepper(offset_text(s.lyrics_offset_ms))),
                ],
            ),
            Block::Group(Some("Closed island"), vec![switch(Key::MediaActivity, "Show what's playing", Some("The song and its cover on the closed island"), s.show_media_activity)]),
        ],
        Section::Popups => vec![Block::Group(
            Some("The island shows a pop-up for"),
            vec![
                switch(Key::HudVolume, "Volume", Some("When you change the volume or mute"), s.hud_volume),
                switch(Key::HudPower, "Charger and battery", Some("When you plug in, unplug or run low"), s.hud_power),
                switch(Key::HudBluetooth, "Bluetooth", Some("When headphones and other devices connect"), s.hud_bluetooth),
            ],
        )],
        Section::Tabs => {
            let pages = start_pages(st);
            let start = PageKind::from_key(&s.start_page);
            let start_name = if pages.contains(&start) { start.title() } else { pages.first().map_or("Music", |p| p.title()) };
            let mut open = vec![switch(Key::RememberPage, "Open where you left off", Some("The page you last had open"), s.remember_page)];
            if !s.remember_page {
                open.push(item(Key::StartPage, "Opens on", None, Ctl::Stepper(start_name.to_string())));
            }
            // Notifications only in a copy that can read them; off, nothing listens.
            let tabs = crate::pages::hideable_tabs(st)
                .iter()
                .map(|&p| {
                    let sub = match p {
                        PageKind::Notifications => Some("Notifications from Windows apps"),
                        PageKind::System => Some("CPU, memory, drives, network and battery"),
                        _ => None,
                    };
                    item(Key::Tab(p), p.title(), sub, Ctl::Switch(Some(!st.tab_hidden(p))))
                })
                .collect();
            vec![Block::Group(Some("When the island opens"), open), Block::Group(Some("Tabs in the island"), tabs), Block::Note("Drag tabs on the island to reorder them. Home always stays visible.")]
        }
        Section::Focus => {
            let p = &s.pomodoro;
            let every = match p.long_every {
                0 => "Never".to_string(),
                1 => "1 session".to_string(),
                n => format!("{n} sessions"),
            };
            vec![
                Block::Group(
                    Some("Focus and break lengths"),
                    vec![
                        item(Key::FocusMin, "Focus", None, Ctl::Stepper(minutes(p.focus_min))),
                        item(Key::ShortBreak, "Short break", None, Ctl::Stepper(minutes(p.short_break_min))),
                        item(Key::LongBreak, "Long break", None, Ctl::Stepper(minutes(p.long_break_min))),
                        item(Key::LongEvery, "Long break after", Some("Focus sessions before a long break"), Ctl::Stepper(every)),
                    ],
                ),
                Block::Group(
                    Some("Automatic focus sessions"),
                    vec![
                        switch(Key::AutoBreaks, "Breaks", Some("A break starts when a focus session ends"), p.auto_start_breaks),
                        switch(Key::AutoFocus, "Focus sessions", Some("The next session starts when a break ends"), p.auto_start_focus),
                    ],
                ),
            ]
        }
        Section::Prayer => {
            let p = &s.prayer;
            let countdown = if p.remind_before_min == 0 { "Off".to_string() } else { minutes(p.remind_before_min) };
            let follow_sub = match p.follow {
                PrayerFollow::Kemenag => "Kemenag's times, the government's Hijri dates",
                PrayerFollow::Muhammadiyah => "Majelis Tarjih's times, the KHGT calendar",
            };
            vec![
                Block::Group(
                    Some("Times and Hijri dates"),
                    vec![item(Key::PrayerCalendar, "Follow", Some(follow_sub), Ctl::Choice(names(&FOLLOWS), chosen(&FOLLOWS, p.follow)))],
                ),
                Block::Group(
                    Some("When it's time"),
                    vec![
                        item(Key::PrayerSound, "Sound", Some("Subuh plays the tone"), Ctl::Choice(names(&SOUNDS), chosen(&SOUNDS, p.sound))),
                        switch(Key::PrayerPause, "Pause music for the adzan", None, p.pause_music),
                        item(Key::PrayerCountdown, "Countdown before each prayer", Some("On the closed island"), Ctl::Stepper(countdown)),
                    ],
                ),
                Block::Group(Some("Place"), vec![switch(Key::PrayerFollow, "Follow my location", Some("Windows' location picks the nearest place"), p.follow_location)]),
                Block::Note("Pick a place by hand on the island's Prayer page."),
            ]
        }
        Section::Ai => {
            let u = &s.usage;
            let mut rows = vec![switch(Key::AiNotices, "Heads-up notices", Some("When a plan's limit gets close, runs out or comes back"), u.notices)];
            if u.notices {
                rows.push(item(Key::AiNear, "Close to the limit at", None, Ctl::Stepper(format!("{} %", st.usage_near_pct()))));
            }
            vec![Block::Group(None, rows), Block::Note("Services, keys and the Oyenza Inference connect are on the AI tab.")]
        }
        Section::Caffeine => {
            let c = s.caffeine.sane();
            let remind = format!("On the island, {} minutes before", caffeine::REMIND_BEFORE);
            vec![
                Block::Group(
                    Some("Last call"),
                    vec![
                        item(Key::CaffeineBedtime, "Bedtime", Some("When you usually go to sleep"), Ctl::Stepper(caffeine::hhmm(c.bedtime.into()))),
                        item(Key::CaffeineHalfLife, "Half-life", Some("Most adults: 2 to 10 hours"), Ctl::Stepper(half_life_text(c.half_life))),
                        item(Key::CaffeineBedLimit, "Left at bedtime", Some("Last call is when more than this of one drink would still be in you at bedtime"), Ctl::Stepper(format!("{} mg", c.bed_limit_mg))),
                        switch(Key::CaffeineRemind, "Remind me before last call", Some(remind.as_str()), c.remind),
                    ],
                ),
                Block::Group(None, vec![item(Key::CaffeineDayLimit, "Day limit", Some("400 mg a day for healthy adults, 200 mg in pregnancy"), Ctl::Stepper(format!("{} mg", c.day_limit_mg)))]),
                Block::Note("Add what you drink on the island's Caffeine page."),
            ]
        }
        Section::Notifications => vec![Block::Notifications],
        Section::About => vec![
            Block::Version,
            Block::Group(
                None,
                vec![
                    switch(Key::CheckUpdates, "Check for updates", Some("Look for new releases every six hours"), s.check_updates),
                    switch(Key::DownloadUpdates, "Download automatically", Some("Always ask before installing"), s.download_updates),
                    item(Key::ReleaseNotes, "What's new", Some("This version's release notes"), Ctl::Button("Open")),
                    item(Key::LyricsCredit, "Lyrics", Some("Synced lyrics come from LRCLIB"), Ctl::Button("lrclib.net")),
                ],
            ),
            Block::Group(
                Some("Files"),
                vec![
                    item(Key::SettingsFile, "Settings file", Some("settings.json, the same settings as a file"), Ctl::Button("Open")),
                    item(Key::DataFolder, "Data folder", Some("Tasks, the Shelf and your Focus history"), Ctl::Button("Open")),
                ],
            ),
        ],
    }
}

// Also accept common Vietnamese search terms without changing the English UI.
fn search_terms(key: Key) -> &'static str {
    match key {
        Key::Autostart => "khoi dong cung windows startup",
        Key::Clock24 => "dong ho gio",
        Key::Sounds | Key::DockSound | Key::HudVolume => "am thanh am luong loa",
        Key::DockAutoHide => "tu an thanh tac vu autohide",
        Key::DockTray => "khay he thong bieu tuong an hidden items system tray icons",
        Key::DockEdge => "vi tri thanh tac vu",
        Key::DockHeight => "chieu cao thanh tac vu",
        Key::DockSize | Key::DockIconScale => "kich thuoc bieu tuong",
        Key::DockOpacity => "do trong suot",
        Key::DockPreviews => "xem truoc cua so preview",
        Key::DockSearch => "tim kiem alt space",
        Key::GameStats => "tro choi hieu nang fps",
        Key::AutoPowerSaving => "tiet kiem pin dien nang",
        Key::AppFont => "phong chu font",
        Key::Glow => "den vien mau sac",
        Key::WinV => "phim tat bang tam",
        Key::AltTab => "phim tat chuyen cua so",
        Key::ExportSettings => "sao luu cai dat",
        Key::RestoreSettings => "khoi phuc cai dat",
        Key::CheckUpdates => "cap nhat",
        Key::Lyrics => "loi bai hat nhac",
        Key::Display => "man hinh",
        _ => "",
    }
}

fn search_blocks(st: &AppState, query: &str) -> Vec<Block> {
    let query = crate::services::search::search_key(query);
    let matches = |text: &str| {
        let text = crate::services::search::search_key(text);
        query.split_whitespace().all(|word| text.contains(word))
    };
    let mut hits = Vec::new();
    for section in sections(st) {
        let name = section.title();
        for b in blocks(section, st) {
            match b {
                Block::Group(title, mut rows) => {
                    let group = title.unwrap_or("");
                    rows.retain(|item| {
                        let choices = match &item.ctl {
                            Ctl::Choice(names, _) => names.join(" "),
                            Ctl::Stepper(value) => value.clone(),
                            _ => String::new(),
                        };
                        matches(&format!("{name} {group} {} {} {} {choices}", search_terms(item.key), item.label, item.sub.as_deref().unwrap_or("")))
                    });
                    if !rows.is_empty() { hits.push(Block::Group(title.or(Some(name)), rows)); }
                }
                Block::Themes if THEMES.iter().any(|(_, name, _)| matches(&format!("Appearance themes giao dien chu de {name}"))) => hits.push(b),
                Block::Notifications if matches("General notifications senders thong bao") => hits.push(b),
                Block::Version if section == Section::About && matches("About version updates") => hits.push(b),
                _ => {}
            }
        }
    }
    if hits.is_empty() { hits.push(Block::Note("No matching settings. Try “tray”, “font” or “power”.")); }
    hits
}

/// The widget id of `key`'s row in `section` (the self-test's film).
#[cfg(windows)]
pub fn row_id(section: Section, st: &AppState, key: Key) -> Option<u64> {
    blocks(section, st).iter().enumerate().find_map(|(bi, b)| match b {
        Block::Group(_, items) => items.iter().position(|it| it.key == key).map(|ri| wid_n(&format!("settingswin.row.{bi}"), ri as u64)),
        _ => None,
    })
}

/// The widget id of `section`'s row in the sidebar (the self-test's film).
#[cfg(windows)]
pub fn nav_id(st: &AppState, section: Section) -> Option<u64> {
    sections(st).iter().position(|s| *s == section).map(|i| wid_n("settingswin.nav", i as u64))
}

/// Step a number of minutes: by 5, by 1 below 5.
fn step_min(v: u32, d: i32, lo: u32, hi: u32) -> u32 {
    let by = if (d < 0 && v <= 5) || (d > 0 && v < 5) { 1 } else { 5 };
    (v as i64 + d as i64 * by).clamp(lo as i64, hi as i64) as u32
}

/// `v` moved `d` steps of `by` along their grid (a value between two goes
/// to the next one that way), kept to `lo..=hi`.
fn step_on(v: i32, d: i32, by: i32, lo: i32, hi: i32) -> i32 {
    let below = v.div_euclid(by) * by;
    let from = if d == 0 {
        v
    } else if d < 0 && below != v {
        below + by
    } else {
        below
    };
    (from + d * by).clamp(lo, hi)
}

/// Milligrams `d` steps along one of Caffeine's mg rows (`BED_LIMIT_MG`, `DAY_LIMIT_MG`).
fn step_mg(v: u16, d: i32, (lo, hi, by): (i32, i32, i32)) -> u16 {
    step_on(i32::from(v), d, by, lo, hi) as u16
}

/// Bedtime `d` quarter hours later (earlier for a negative `d`), within
/// the times offered (`caffeine::BEDTIMES`, which counts on from 24:00 after
/// midnight), kept as minutes after midnight.
fn step_bedtime(bedtime: u16, d: i32) -> u16 {
    let day = caffeine::DAY as i32;
    let mut v = i32::from(bedtime) % day;
    if v < caffeine::DAY_START as i32 {
        v += day;
    }
    let (lo, hi) = (i32::from(*caffeine::BEDTIMES.start()), i32::from(*caffeine::BEDTIMES.end()));
    (step_on(v, d, BEDTIME_STEP, lo, hi) % day) as u16
}

/// The half-life `d` places along `caffeine::HALF_LIVES` (one between two
/// goes to the next one that way), within its ends.
fn step_half_life(h: f32, d: i32) -> f32 {
    let list = caffeine::HALF_LIVES;
    (0..d.unsigned_abs()).fold(h, |h, _| {
        if d > 0 {
            list.iter().copied().find(|x| *x > h + 0.01).unwrap_or(list[list.len() - 1])
        } else {
            list.iter().rev().copied().find(|x| *x < h - 0.01).unwrap_or(list[0])
        }
    })
}

/// Carry out `act` on the row `key`. Settings save through
/// `Command::SaveSettings`, as the island's pages save them.
pub fn apply(st: &mut AppState, key: Key, act: Act) {
    let theme = st.settings.theme;
    let s = &mut st.settings;
    let step = if let Act::Step(d) = act { d } else { 0 };
    match key {
        Key::Autostart => {
            if let Some(on) = st.ui.autostart {
                st.cmd(Command::SetAutostart(!on));
            }
            return;
        }
        Key::Sounds => s.sounds = !s.sounds,
        Key::Clock24 => s.use_24h = !s.use_24h,
        Key::CheckUpdates => s.check_updates = !s.check_updates,
        Key::DownloadUpdates => s.download_updates = !s.download_updates,
        Key::SystemHistory => s.system_history = !s.system_history,
        Key::FontPackage => {
            st.cmd(Command::FontPackage);
            return;
        }
        Key::AppFont => match act {
            Act::Step(-1 | 1) => s.app_font = crate::fonts::choice(&s.app_font, step).into(),
            _ => return,
        },
        Key::IdleLook => {
            let looks = status::looks(theme);
            match act {
                Act::Pick(i) if i < looks.len() => s.idle_style = looks[i],
                _ => return,
            }
        }
        Key::Glow => match act {
            Act::Pick(i) if i < GLOW_STYLES.len() => s.glow = GLOW_STYLES[i].0,
            _ => return,
        },
        Key::AuraPalette => match act {
            Act::Pick(i) if i < AURA_COLORS.len() => s.aura_color = AURA_COLORS[i].0,
            _ => return,
        },
        Key::AuraRgb => match act {
            Act::Rgb(rgb) => s.aura_rgb = rgb,
            _ => return,
        },
        Key::GlowWidth => match act {
            Act::Pick(i) => {
                use poni_core::settings::GlowWidth;
                s.glow_width = [GlowWidth::Thin, GlowWidth::Normal, GlowWidth::Bold].get(i).copied().unwrap_or_default();
            }
            _ => return,
        },
        Key::GlowSpeed => match act {
            Act::Pick(i) => {
                use poni_core::settings::GlowSpeed;
                s.glow_speed = [GlowSpeed::Slow, GlowSpeed::Normal, GlowSpeed::Fast].get(i).copied().unwrap_or_default();
            }
            _ => return,
        },
        Key::GlowColor => match act {
            Act::Pick(i) => s.glow_color = poni_core::settings::GlowColor::ALL.get(i).copied().unwrap_or_default(),
            _ => return,
        },
        Key::HoverDelay => match act {
            Act::Pick(i) if i < HOVER.len() => s.hover_delay_ms = HOVER[i].0,
            _ => return,
        },
        Key::CloseDelay => match act {
            Act::Pick(i) if i < CLOSE.len() => s.collapse_delay_ms = CLOSE[i].0,
            _ => return,
        },
        Key::Width => s.expanded_width = (s.expanded_width + step as f32 * WIDTH_STEP).clamp(480.0, 900.0),
        Key::Display => match act {
            Act::Pick(i) if i < DISPLAYS.len() => s.monitor = DISPLAYS[i].0,
            _ => return,
        },
        Key::Fullscreen => match act {
            Act::Pick(i) if i < FULLSCREEN.len() => s.hide_in_fullscreen = FULLSCREEN[i].0,
            _ => return,
        },
        Key::GameFps => s.game_fps = !s.game_fps,
        Key::GameGpu => s.game_gpu = !s.game_gpu,
        Key::GameTemp => s.game_temp = !s.game_temp,
        Key::GameCpu => s.game_cpu = !s.game_cpu,
        Key::GameCpuTemp => s.game_cpu_temp = !s.game_cpu_temp,
        Key::GameRam => s.game_ram = !s.game_ram,
        Key::GameStats => s.game_stats = !s.game_stats,
        Key::AutoPowerSaving => s.auto_power_saving = !s.auto_power_saving,
        Key::Dock => s.dock = !s.dock,
        Key::DockEdge => if let Act::Pick(i) = act {
            use poni_core::settings::DockEdge;
            s.dock_options.edge = [DockEdge::Auto, DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockMonitors => if let Act::Pick(i) = act {
            use poni_core::settings::DockMonitors;
            s.dock_options.monitors = [DockMonitors::All, DockMonitors::Primary, DockMonitors::Island].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockAutoHide => if let Act::Pick(i) = act {
            use poni_core::settings::DockHide;
            s.dock_options.hide = [DockHide::Never, DockHide::Maximized].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockMonitorApps => s.dock_options.monitor_apps = !s.dock_options.monitor_apps,
        Key::DockSyncPins => s.dock_options.sync_windows_pins = !s.dock_options.sync_windows_pins,
        Key::DockApps => if let Act::Pick(i) = act {
            use poni_core::settings::DockApps;
            s.dock_options.apps = [DockApps::All, DockApps::Pinned, DockApps::Running].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockFloating => s.dock_options.floating = !s.dock_options.floating,
        Key::DockWidth => s.dock_options.full_width = !s.dock_options.full_width,
        Key::DockSpeed => if let Act::Pick(i) = act {
            use poni_core::settings::DockSpeed;
            s.dock_options.speed = [DockSpeed::Slow, DockSpeed::Normal, DockSpeed::Fast].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockAlign => if let Act::Pick(i) = act {
            use poni_core::settings::DockAlign;
            s.dock_options.vertical_align = [DockAlign::Start, DockAlign::Centre].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockZoom => s.dock_options.zoom = !s.dock_options.zoom,
        Key::DockTray => if let Act::Pick(i) = act {
            use poni_core::settings::DockTray;
            s.dock_options.tray = [DockTray::None, DockTray::Primary, DockTray::All].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockBadges => s.dock_options.badges = !s.dock_options.badges,
        Key::DockDesktop => s.dock_options.desktop = !s.dock_options.desktop,
        Key::DockDesktopLine => s.dock_options.desktop_line = !s.dock_options.desktop_line,
        Key::DockMic => s.dock_options.mic = !s.dock_options.mic,
        Key::DockNetwork => s.dock_options.network = !s.dock_options.network,
        Key::DockNetSpeed => s.dock_options.net_speed = !s.dock_options.net_speed,
        Key::DockLanguage => s.dock_options.language = !s.dock_options.language,
        Key::DockWheelVolume => s.dock_options.wheel_volume = !s.dock_options.wheel_volume,
        Key::DockReserve => s.dock_options.reserve_space = !s.dock_options.reserve_space,
        Key::DockPreviews => s.dock_options.previews = !s.dock_options.previews,
        Key::WinV => s.dock_options.win_v = !s.dock_options.win_v,
        Key::AltTab => s.dock_options.alt_tab = !s.dock_options.alt_tab,
        Key::DockNumberKeys => s.dock_options.number_keys = !s.dock_options.number_keys,
        Key::DockGlass => s.dock_options.glass_blur = !s.dock_options.glass_blur,
        Key::DockOpacity => s.dock_options.opacity = (s.dock_options.opacity as i32 + step * 5).clamp(30, 100) as u32,
        Key::DockFollowTheme => s.dock_options.follow_theme = !s.dock_options.follow_theme,
        Key::DockIconScale => s.dock_options.icon_scale = (s.dock_options.icon_scale as i32 + step * 10).clamp(100, 150) as u32,
        Key::DockQuick => if let Act::Pick(i) = act {
            use poni_core::settings::DockQuick;
            s.dock_options.quick = [DockQuick::Off, DockQuick::Auto, DockQuick::Always].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockBattery => if let Act::Pick(i) = act {
            use poni_core::settings::DockBattery;
            s.dock_options.battery = [DockBattery::Control, DockBattery::Today, DockBattery::Windows].get(i).copied().unwrap_or_default();
        } else { return; },
        Key::DockStartLogo => if let Act::Pick(i) = act {
            use poni_core::settings::DockStartLogo;
            s.dock_options.start_cat = i == 0;
            if i > 0 { s.dock_options.start_logo = [DockStartLogo::Accent, DockStartLogo::White, DockStartLogo::Windows].get(i - 1).copied().unwrap_or_default(); }
        } else { return; },
        Key::DockReplaceWindows => s.dock_options.replace_windows = !s.dock_options.replace_windows,
        Key::DockHideFullscreen => s.dock_options.hide_fullscreen = !s.dock_options.hide_fullscreen,
        Key::DockStart => s.dock_options.start = !s.dock_options.start,
        Key::DockSearch => s.dock_options.search = !s.dock_options.search,
        Key::DockSound => s.dock_options.sound = !s.dock_options.sound,
        Key::DockClock => s.dock_options.clock = !s.dock_options.clock,
        Key::DockHeight => {
            let d = &mut s.dock_options;
            let base = if d.height == 0 { d.size + 16 } else { d.height };
            let height = base as i32 + step * 4;
            d.height = if height < 32 || height == d.size as i32 + 16 { 0 } else { height.min(104) as u32 };
        }
        Key::DockSize => s.dock_options.size = (s.dock_options.size as i32 + step * 4).clamp(32, 72) as u32,
        Key::DockGap => s.dock_options.gap = (s.dock_options.gap as i32 + step * 2).clamp(0, 24) as u32,
        Key::GameDetect => {
            if let Act::Pick(i) = act {
                use poni_core::settings::GameDetect;
                s.game_detect = [GameDetect::Strict, GameDetect::Normal, GameDetect::Any].get(i).copied().unwrap_or_default();
            } else {
                return;
            }
        }
        Key::Lyrics => s.lyrics = !s.lyrics,
        Key::Pronunciation => s.lyrics_pronunciation = !s.lyrics_pronunciation,
        Key::MediaActivity => s.show_media_activity = !s.show_media_activity,
        // + shows the lines later, as people hear a late line.
        Key::LyricsOffset => s.lyrics_offset_ms = (s.lyrics_offset_ms - step * OFFSET_STEP).clamp(-5000, 5000),
        Key::HudVolume => s.hud_volume = !s.hud_volume,
        Key::HudPower => s.hud_power = !s.hud_power,
        Key::HudBluetooth => s.hud_bluetooth = !s.hud_bluetooth,
        Key::RememberPage => s.remember_page = !s.remember_page,
        Key::StartPage => {
            let pages = start_pages(st);
            if pages.is_empty() || step == 0 {
                return;
            }
            let at = pages.iter().position(|p| p.key() == st.settings.start_page).unwrap_or(0) as i32;
            let next = (at + step).rem_euclid(pages.len() as i32) as usize;
            st.settings.start_page = pages[next].key().to_string();
        }
        Key::Tab(p) => {
            let hidden = &mut s.hidden_tabs;
            match hidden.iter().position(|k| k == p.key()) {
                Some(i) => {
                    hidden.remove(i);
                }
                None => hidden.push(p.key().to_string()),
            }
        }
        Key::FocusMin => s.pomodoro.focus_min = step_min(s.pomodoro.focus_min, step, 1, 180),
        Key::ShortBreak => s.pomodoro.short_break_min = (s.pomodoro.short_break_min as i32 + step).clamp(1, 60) as u32,
        Key::LongBreak => s.pomodoro.long_break_min = step_min(s.pomodoro.long_break_min, step, 1, 120),
        Key::LongEvery => s.pomodoro.long_every = (s.pomodoro.long_every as i32 + step).clamp(0, 12) as u32,
        Key::AutoBreaks => s.pomodoro.auto_start_breaks = !s.pomodoro.auto_start_breaks,
        Key::AutoFocus => s.pomodoro.auto_start_focus = !s.pomodoro.auto_start_focus,
        Key::PrayerSound => match act {
            Act::Pick(i) if i < SOUNDS.len() => s.prayer.sound = SOUNDS[i].0,
            _ => return,
        },
        Key::PrayerCountdown => s.prayer.remind_before_min = step_min(s.prayer.remind_before_min, step, 0, 60),
        Key::PrayerPause => s.prayer.pause_music = !s.prayer.pause_music,
        Key::PrayerFollow => s.prayer.follow_location = !s.prayer.follow_location,
        Key::PrayerCalendar => match act {
            Act::Pick(i) if i < FOLLOWS.len() => s.prayer.follow = FOLLOWS[i].0,
            _ => return,
        },
        Key::CaffeineBedtime => s.caffeine.bedtime = step_bedtime(s.caffeine.sane().bedtime, step),
        Key::CaffeineHalfLife => s.caffeine.half_life = step_half_life(s.caffeine.sane().half_life, step),
        Key::CaffeineBedLimit => s.caffeine.bed_limit_mg = step_mg(s.caffeine.sane().bed_limit_mg, step, BED_LIMIT_MG),
        Key::CaffeineDayLimit => s.caffeine.day_limit_mg = step_mg(s.caffeine.sane().day_limit_mg, step, DAY_LIMIT_MG),
        Key::CaffeineRemind => s.caffeine.remind = !s.caffeine.remind,
        Key::AiNotices => s.usage.notices = !s.usage.notices,
        Key::AiNear => s.usage.near_pct = (s.usage.near_pct as i32 + step * 5).clamp(50, 95) as u8,
        Key::ExportSettings | Key::RestoreSettings => {
            st.cmd(if key == Key::ExportSettings { Command::ExportSettings } else { Command::RestoreSettings });
            return;
        }
        Key::SettingsFile => {
            st.cmd(Command::OpenPath(crate::paths::settings_path().to_string_lossy().into_owned()));
            return;
        }
        Key::DataFolder => {
            st.cmd(Command::OpenPath(crate::paths::data_dir().to_string_lossy().into_owned()));
            return;
        }
        Key::ReleaseNotes => {
            st.cmd(Command::OpenUrl(crate::version::notes_url()));
            return;
        }
        Key::LyricsCredit => {
            st.cmd(Command::OpenUrl("https://lrclib.net".into()));
            return;
        }
    }
    st.cmd(Command::SaveSettings);
}

// ---------------------------------------------------------------- the view

/// Where the content goes in the window that shows it.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// The card: what the window shows of the content (DIPs).
    pub card: Rect,
    /// The window draws its own shadow, edge and close button (Windows' is
    /// borderless); the Mac's window has the system's.
    pub own_chrome: bool,
    /// Room at the top of the sidebar for the Mac's window buttons.
    pub top: f32,
    /// Everything lands where it's going at once: the system asks for less
    /// motion, or a picture is taken.
    pub still: bool,
}

/// What a frame of the window asked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Painted {
    /// A click changed something: draw it again (after the app ran the
    /// commands it pushed).
    pub again: bool,
    /// The close button was clicked.
    pub close: bool,
    /// Something still glides: draw the next frame at the display's rate.
    pub moving: bool,
}

/// The content and its input, whichever window shows it.
pub struct View {
    pub input: Input,
    hits: Vec<Hit>,
    pub section: Section,
    query: String,
    scroll: Scroll,
    motion: Motion,
    /// Something it shows changed: draw it again.
    pub dirty: bool,
    /// Something glided in the last frame: the window keeps drawing frames.
    pub moving: bool,
}

/// `a` and `b` together.
fn span(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x0, y0, a.right().max(b.right()) - x0, a.bottom().max(b.bottom()) - y0)
}

/// How far the content is scrolled (DIPs): where it is, where it's going
/// (a wheel glides there; a trackpad goes there at once, under the
/// fingers), and how tall it was last drawn.
#[derive(Default)]
struct Scroll {
    at: f32,
    to: f32,
    content_h: f32,
    /// A trackpad's points since the last frame.
    pending: f32,
    reset: Option<usize>,
}

impl View {
    pub fn new(section: Section) -> Self {
        View { input: Input::default(), hits: Vec::new(), section, query: String::new(), scroll: Scroll::default(), motion: Motion::default(), dirty: true, moving: false }
    }

    /// Show `section`, from outside the window (it opens on it): no glide,
    /// it's there at once.
    pub fn show_section(&mut self, section: Section) {
        if section != self.section || !self.query.is_empty() {
            self.query.clear();
            self.section = section;
            self.scroll = Scroll::default();
            self.input.focused = None;
            self.motion.leave_section();
        }
        self.motion.snap_next = true;
        self.dirty = true;
    }

    pub fn cancel_reset(&mut self) -> bool {
        self.scroll.reset.take().is_some()
    }

    pub fn focus_search(&mut self) {
        self.cancel_reset();
        self.input.focused = Some(wid("settingswin.search"));
        self.input.caret = self.query.chars().count();
    }

    /// The hit under `p` in the last frame.
    pub fn hit_at(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(p)).copied()
    }

    /// Where the widget `id` was in the last frame (the self-test's film).
    #[cfg(windows)]
    pub fn hit_rect(&self, id: u64) -> Option<Rect> {
        self.hits.iter().find(|h| h.id == id).map(|h| h.rect)
    }

    /// The pointer's cursor over `p`.
    pub fn cursor_at(&self, p: Point) -> CursorKind {
        self.hit_at(p).map_or(CursorKind::Arrow, |h| h.cursor)
    }

    /// The pointer moved to `p`. True when what's under it changed (or a
    /// press is held): the window is drawn again only then.
    pub fn hover(&mut self, p: Point) -> bool {
        let was = self.input.mouse.and_then(|m| self.hit_at(m)).map(|h| h.id);
        let entered = self.input.mouse.is_none();
        self.input.mouse = Some(p);
        entered || self.input.down || was != self.hit_at(p).map(|h| h.id)
    }

    /// The pointer left the window.
    pub fn leave(&mut self) {
        self.input.mouse = None;
    }

    pub fn press(&mut self, p: Point) {
        self.input.mouse = Some(p);
        self.input.down = true;
        self.input.just_pressed = true;
        self.input.press_pos = Some(p);
        self.input.pressed_id = self.hit_at(p).map(|h| h.id);
        if let Some(id) = self.scroll.reset {
            if self.input.pressed_id != Some(wid_n("settingswin.confirm", id as u64)) {
                self.cancel_reset();
            }
        }
    }

    /// The button came up at `p`: a click when it's still on what it went
    /// down on (it shows on the next frame).
    pub fn release(&mut self, p: Point) {
        self.input.mouse = Some(p);
        if let (Some(pid), Some(h)) = (self.input.pressed_id, self.hit_at(p).map(|h| h.id)) {
            if pid == h {
                self.input.clicked = Some((h, MouseButton::Left));
            }
        }
        if self.input.down {
            self.input.released = self.input.pressed_id.map(|id| (id, p));
        }
        self.input.down = false;
        self.input.pressed_id = None;
    }

    /// A mouse wheel: whole notches, the content glides.
    pub fn wheel(&mut self, p: Point, notches: f32) {
        self.input.mouse = Some(p);
        self.input.wheel += notches;
    }

    /// What the next frame of a glide must redraw (DIPs): only what still
    /// moves. None = nothing moves, or the whole window must be drawn.
    pub fn next_clip(&self) -> Option<Rect> {
        self.motion.next.filter(|_| self.moving && !self.dirty)
    }

    /// A trackpad: `points` (+ = up), the content follows the fingers.
    pub fn scroll_by(&mut self, p: Point, points: f32) {
        self.input.mouse = Some(p);
        self.scroll.pending += points;
    }

    /// Draw the window on `c` for `st`, light or dark.
    pub fn draw(&mut self, c: &mut Canvas, st: &mut AppState, now: f64, frame: Frame, light: bool) -> Painted {
        self.dirty = false;
        // A section that went away (Prayer times switched off) is General.
        if !self.section.shown(st) {
            self.section = Section::General;
            self.scroll = Scroll::default();
            self.motion.leave_section();
        }
        self.motion.begin(now, frame.still || st.power.saver);
        self.input.still = self.motion.snap;
        let mut out = Painted::default();
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        {
            let mut ui = Ui::new(c, &mut self.input, &mut hits, now);
            match draw(&mut ui, st, self.section, frame, light, &mut self.scroll, &mut self.motion, &mut self.query) {
                Some(Nav::Section(s)) => {
                    self.query.clear();
                    ui.input.focused = None;
                    self.section = s;
                    self.scroll = Scroll::default();
                    self.motion.leave_section();
                    out.again = true;
                }
                Some(Nav::Close) => out.close = true,
                None => {}
            }
            out.again |= ui.repaint_requested();
            for feedback in ui.input.feedback.iter().filter(|f| f.seen && f.moving()) {
                if let Some(hit) = ui.hits.iter().find(|h| h.id == feedback.id) {
                    self.motion.cover(hit.rect.inset(-10.0, -2.0));
                    self.motion.moving = true;
                }
            }
        }
        self.hits = hits;
        self.input.end_frame();
        out.moving = self.motion.moving;
        self.moving = out.moving;
        out
    }
}

impl Drop for View {
    /// The window closes: the Diorama card's picture goes with it, so
    /// nothing of the window stays at rest.
    fn drop(&mut self) {
        let _ = DIORAMA_KEPT.try_with(|kept| kept.try_borrow_mut().map(|mut k| k.take()));
    }
}

// ---------------------------------------------------------------- motion

/// How fast a value glides: a critically damped spring of this many
/// radians a second, so it never overshoots and has all but arrived after
/// about 4.5 / pace seconds.
/// Hover and press washes: about a tenth of a second.
const WASH: f32 = 46.0;
/// A switch's knob and colour.
const SWITCHING: f32 = 24.0;
/// A highlight going to another row or choice.
const SLIDE: f32 = 24.0;
/// The content after a mouse wheel.
const SCROLLING: f32 = 22.0;
/// A motion's first step out of rest: about one refresh (144 Hz's is 1/144,
/// 60 Hz's 1/60), however long the window was still.
const FIRST_STEP: f32 = 1.0 / 120.0;

/// Values that glide to where they're going, a step a frame at the
/// display's own rate (120 Hz on ProMotion, 144 Hz on a 144 Hz screen),
/// and stop there. Only answers to the person move: a value first asked
/// for starts where it's going, so the window opens complete.
#[derive(Default)]
struct Motion {
    /// Each value, its speed, and whether it is the section's content's,
    /// by key.
    vals: HashMap<u64, (f32, f32, bool)>,
    /// Values asked for from now on (this frame) are the section's content's.
    content: bool,
    /// Seconds since the last frame, at most a thirtieth: a long pause
    /// doesn't jump.
    dt: f32,
    last: f64,
    /// Something hasn't arrived yet.
    moving: bool,
    /// This frame, everything lands at once.
    snap: bool,
    /// So does the next one (a section opened from outside).
    snap_next: bool,
    /// Where what still moves will be drawn on the next frame (from where
    /// it is to where it's going): a frame of a glide redraws only that.
    next: Option<Rect>,
}

impl Motion {
    fn begin(&mut self, now: f64, still: bool) {
        // Out of rest, a motion starts with one refresh's step, not the whole
        // time since the last frame (a jump on its first frame).
        let dt = if self.moving { (now - self.last) as f32 } else { FIRST_STEP };
        self.dt = dt.clamp(0.0, 1.0 / 30.0);
        self.last = now;
        self.moving = false;
        self.snap = still || std::mem::take(&mut self.snap_next);
        self.next = None;
        self.content = false;
    }

    /// Another section opens: its rows start where they're going, not where
    /// the last section's rows in their place were (a switch would slide).
    fn leave_section(&mut self) {
        self.vals.retain(|_, v| !v.2);
    }

    /// Something in `r` still moves: the next frame redraws it.
    fn cover(&mut self, r: Rect) {
        self.next = Some(match self.next {
            Some(n) => {
                let (x0, y0) = (n.x.min(r.x), n.y.min(r.y));
                Rect::new(x0, y0, n.right().max(r.right()) - x0, n.bottom().max(r.bottom()) - y0)
            }
            None => r,
        });
    }

    /// `key`'s value this frame on its way to `target` at `pace`; within
    /// `near` it has arrived.
    fn glide(&mut self, key: u64, target: f32, pace: f32, near: f32) -> f32 {
        let content = self.content;
        let e = self.vals.entry(key).or_insert((target, 0.0, content));
        let (x, v, _) = *e;
        if self.snap || ((x - target).abs() < near && v.abs() < near * pace) {
            *e = (target, 0.0, content);
            return target;
        }
        self.moving = true;
        if self.dt <= 0.0 {
            return x;
        }
        let (t, d) = (self.dt, x - target);
        let k = (-pace * t).exp();
        let nd = (d + (v + pace * d) * t) * k;
        let nv = (v - pace * (v + pace * d) * t) * k;
        *e = (target + nd, nv, content);
        target + nd
    }

    /// A 0..1 value (an opacity, a switch's way across): within 0.4 % it
    /// has arrived.
    fn fade(&mut self, key: u64, target: f32, pace: f32) -> f32 {
        self.glide(key, target, pace, 0.004)
    }

    /// A position or a size, in DIPs: within a third of one it has arrived
    /// (under a pixel at any scale), so no frames go to a tail nobody sees.
    fn slide(&mut self, key: u64, target: f32, pace: f32) -> f32 {
        self.glide(key, target, pace, 0.3)
    }

    /// Put `key` at `value` now (a trackpad's scroll).
    fn jump(&mut self, key: u64, value: f32) {
        self.vals.insert(key, (value, 0.0, self.content));
    }
}

/// A key for one of a widget's moving values.
fn mkey(id: u64, what: u64) -> u64 {
    id.wrapping_mul(0x9E3779B97F4A7C15) ^ what
}

const K_WASH: u64 = 1;
const K_ON: u64 = 2;
const K_X: u64 = 3;
const K_W: u64 = 4;
const K_Y: u64 = 5;
const K_LIT: u64 = 6;

// ---------------------------------------------------------------- drawing

/// Where a click in the window's frame goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nav {
    Section(Section),
    Close,
}

/// The whole window: the card, the sidebar and the section. Returns the
/// section picked in the sidebar, or the close button.
fn draw(ui: &mut Ui, st: &mut AppState, section: Section, frame: Frame, light: bool, sc: &mut Scroll, m: &mut Motion, query: &mut String) -> Option<Nav> {
    let card = frame.card;
    let sf = surfaces(light);
    // Windows' borderless window: its own shadow and rounded corners.
    let radius = if frame.own_chrome { RADIUS } else { 0.0 };
    ui.c.unthemed(|c| {
        if frame.own_chrome {
            let shadow = Color::black(if light { 0.30 } else { 0.55 });
            c.rrect_shadow(card.offset(0.0, 4.0), RADIUS, shadow, &crate::pill::shape::SHADOW_RAMP);
        }
        c.fill_rrect(card, radius, sf.ground);
    });
    // The sidebar: the card's left part in its own shade, rounded only where
    // the card is. Nothing of it reaches past its edge, so no clip is needed
    // (a glide's frame elsewhere doesn't draw it).
    let side = Rect::new(card.x, card.y, SIDEBAR_W, card.h);
    ui.c.unthemed(|c| {
        c.fill_rrect(side, radius, sf.sidebar);
        if radius > 0.0 {
            c.fill_rect(Rect::new(side.right() - radius, side.y, radius, side.h), sf.sidebar);
        }
    });
    let px = 1.0 / ui.c.scale().max(0.5);
    ui.c.fill_rect(Rect::new(side.right() - px, side.y, px, side.h), RULE);
    if frame.own_chrome {
        ui.c.stroke_rrect(card.inset(px / 2.0, px / 2.0), RADIUS, EDGE, px);
    }

    let picked = draw_sidebar(ui, st, side, section, frame.top, m);
    let content = Rect::new(side.right() + PAD, card.y, card.right() - side.right() - 2.0 * PAD, card.h);
    let field = Rect::new(content.right() - 310.0, card.y + TITLE_Y, 210.0, TITLE_H);
    let edit = ui.text_input_row(wid("settingswin.search"), field, query, "Search settings  Ctrl+F", 80, st.accent, Some(Icon::Search));
    let clear = !query.is_empty() && ui.pill_button(wid("settingswin.clear"), Rect::new(field.right() + 6.0, field.y, 54.0, TITLE_H), "Clear", None, palette::SURFACE, palette::TEXT).clicked;
    if clear || edit.cancelled {
        query.clear();
        ui.input.focused = None;
        ui.request_repaint();
    }
    if edit.changed || clear || edit.cancelled {
        *sc = Scroll::default();
        m.leave_section();
        ui.input.pressed_id = None;
    }
    let searching = !query.trim().is_empty();
    let title = if searching { "Search results" } else { section.title() };
    ui.c.text(title, Rect::new(content.x, card.y + TITLE_Y, field.x - content.x - 8.0, TITLE_H), &TextStyle::new(22.0).weight(Weight::Bold));
    let close = frame.own_chrome && draw_close(ui, card, m);

    let view = Rect::new(content.x - PAD / 2.0, card.y + CONTENT_Y, content.w + PAD, card.bottom() - CONTENT_Y - card.y - 1.0);
    // From here on, the section's own: its scroll and rows, whose values go
    // when another section opens.
    m.content = true;
    // Scrolling: a wheel glides to where it points, a trackpad follows the fingers.
    let max_scroll = (sc.content_h - view.h + 16.0).max(0.0);
    let wheel = ui.wheel_in(view);
    if wheel != 0.0 {
        sc.to -= wheel * WHEEL_STEP;
    }
    let skey = mkey(wid("settingswin.scroll"), K_Y);
    if sc.pending != 0.0 {
        sc.to = (sc.to - sc.pending).clamp(0.0, max_scroll);
        sc.pending = 0.0;
        m.jump(skey, sc.to);
    }
    sc.to = sc.to.clamp(0.0, max_scroll);
    sc.at = m.slide(skey, sc.to, SCROLLING);
    if sc.at != sc.to {
        // The whole content moves, and the edge it scrolls under.
        m.cover(view.inset(0.0, -2.0));
    }
    ui.c.clip(view);
    let mut y = view.y - sc.at;
    let x = content.x;
    if wheel != 0.0 { sc.reset = None; }
    let results = if searching { search_blocks(st, query) } else { blocks(section, st) };
    for (bi, b) in results.into_iter().enumerate() {
        if !searching {
            if let Some(group) = ResetGroup::for_block(&b) {
                let header = Rect::new(x, y, content.w, 24.0);
                if header.y >= view.y && header.bottom() <= view.bottom() {
                    draw_reset(ui, st, bi, group, header, &mut sc.reset);
                }
                // Named groups and the theme picker already reserve a heading.
                y += if matches!(b, Block::Group(Some(_), _) | Block::Themes) { 0.0 } else { 32.0 };
            }
        }
        y = draw_block(ui, st, &b, bi, Rect::new(x, y, content.w, 0.0), view, &sf, m);
    }
    ui.c.unclip();
    sc.content_h = y + sc.at - view.y;
    // The edge the content scrolls under.
    if sc.at > 0.5 {
        ui.c.fill_rect(Rect::new(view.x, view.y, view.w, px), RULE);
    }
    if close {
        return Some(Nav::Close);
    }
    picked.filter(|p| *p != section || !query.is_empty()).map(Nav::Section)
}

/// The close button at the card's top right (Windows). True when clicked.
fn draw_close(ui: &mut Ui, card: Rect, m: &mut Motion) -> bool {
    let r = Rect::new(card.right() - 14.0 - 28.0, card.y + 14.0, 28.0, 28.0);
    let id = wid("settingswin.close");
    let (resp, fx) = ui.action(id, r);
    let to = if resp.pressed { 0.8 } else if resp.hovered { 0.6 } else { 0.0 };
    let a = m.fade(mkey(id, K_WASH), to, WASH);
    if a != to {
        m.cover(r);
    }
    if a > 0.0 {
        ui.c.fill_rrect(r, 8.0, palette::RED.with_alpha(a));
    }
    let t = (a / 0.6).min(1.0);
    let x = fx.icon(Rect::from_center(r.center(), 14.0, 14.0));
    ui.c.icon(Icon::Close, x, palette::TEXT_DIM.mul_alpha(1.0 - t));
    if t > 0.0 {
        ui.c.icon(Icon::Close, x, palette::ON_ACCENT.mul_alpha(t));
    }
    if resp.hovered {
        let tip = Rect::new(card.right() - 60.0, r.bottom() + 2.0, 56.0, 18.0);
        ui.c.text("Close", tip, &TextStyle::footnote().center());
    }
    resp.clicked
}

/// The sidebar: Oyen's tile and the window's name, then a row per section
/// (About at the bottom). The highlight glides to the section picked.
/// `top`: room for the Mac's window buttons.
fn draw_sidebar(ui: &mut Ui, st: &mut AppState, side: Rect, section: Section, top: f32, m: &mut Motion) -> Option<Section> {
    let icon_c = Point::new(side.x + 20.0 + 12.0, side.y + top + 32.0);
    crate::oyen::app_icon(ui.c, icon_c, 24.0);
    ui.c.text("Advanced settings", Rect::new(icon_c.x + 20.0, side.y + top + 20.0, side.w - 60.0, 24.0), &TextStyle::headline());
    let list = sections(st);
    let about_at = side.bottom() - 12.0 - NAV_H;
    let row_y = |i: usize, s: Section| if s == Section::About { about_at } else { side.y + top + NAV_Y + i as f32 * (NAV_H + NAV_GAP) };
    // The highlight, under the rows.
    let sel_key = mkey(wid("settingswin.nav.sel"), K_Y);
    if let Some(i) = list.iter().position(|s| *s == section) {
        let to = row_y(i, section);
        let y = m.slide(sel_key, to, SLIDE);
        let r = Rect::new(side.x + 10.0, y, side.w - 20.0, NAV_H);
        if y != to {
            m.cover(span(r, Rect::new(r.x, to, r.w, r.h)));
        }
        ui.c.fill_rrect(r, 8.0, Color::white(0.12));
    }
    let mut picked = None;
    for (i, s) in list.iter().enumerate() {
        let r = Rect::new(side.x + 10.0, row_y(i, *s), side.w - 20.0, NAV_H);
        let id = wid_n("settingswin.nav", i as u64);
        let (resp, fx) = ui.action(id, r);
        if resp.clicked {
            picked = Some(*s);
        }
        let on = *s == section;
        let to = if on { 0.0 } else if resp.pressed { 0.09 } else if resp.hovered { 0.05 } else { 0.0 };
        let wash = m.fade(mkey(id, K_WASH), to, WASH);
        if wash != to {
            m.cover(r);
        }
        if wash > 0.0 {
            ui.c.fill_rrect(r, 8.0, Color::white(wash));
        }
        let tile = Rect::new(r.x + 8.0, r.center().y - NAV_TILE / 2.0, NAV_TILE, NAV_TILE);
        let tx = tile.right() + 10.0;
        let tile = fx.icon(tile);
        if *s == Section::About {
            crate::oyen::app_icon(ui.c, tile.center(), tile.w);
        } else {
            ui.c.fill_rrect(tile, 6.0, s.tint());
            ui.c.icon(s.icon(), fx.icon(Rect::from_center(tile.center(), 14.0, 14.0)), palette::ON_ACCENT);
        }
        let style = TextStyle::body().weight(if on { Weight::Semibold } else { Weight::Regular }).color(if on { palette::TEXT } else { Color::white(0.82) });
        ui.c.text(s.title(), Rect::new(tx, r.y, (r.right() - tx - 6.0).max(0.0), r.h), &style);
    }
    picked
}

/// Where `r` meets the scrolled view (None = not on screen): widgets take
/// the pointer only there.
fn visible(r: Rect, view: Rect) -> Option<Rect> {
    let x0 = r.x.max(view.x);
    let y0 = r.y.max(view.y);
    let x1 = r.right().min(view.right());
    let y1 = r.bottom().min(view.bottom());
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

fn row_h(it: &Item) -> f32 {
    if matches!(it.ctl, Ctl::Rgb(_)) {
        90.0
    } else if it.sub.is_some() {
        ROW_H_SUB
    } else {
        ROW_H
    }
}

#[derive(Clone, Copy)]
enum ResetGroup {
    Theme,
    Notifications,
    Rows(Key),
}

impl ResetGroup {
    fn for_block(block: &Block) -> Option<Self> {
        match block {
            Block::Themes => Some(Self::Theme),
            Block::Notifications => Some(Self::Notifications),
            Block::Group(_, rows) => match rows.first()?.key {
                Key::ExportSettings | Key::SettingsFile => None,
                key => Some(Self::Rows(key)),
            },
            _ => None,
        }
    }

    // Copy just the controls in this card. Never reset Windows startup, pins,
    // Start folders, notification history, sender preferences or tray positions.
    fn apply(self, st: &mut AppState) {
        let s = &mut st.settings;
        let defaults = poni_core::settings::Settings::default();
        macro_rules! reset {
            ($($field:ident $(.$part:ident)?),+) => {{
                $(s.$field$(.$part)? = defaults.$field$(.$part)?;)+
            }}
        }
        macro_rules! dock {
            ($($field:ident),+) => { reset!($(dock_options.$field),+) }
        }
        match self {
            Self::Theme => reset!(theme),
            Self::Notifications => reset!(notifications.notch_only, notifications.who, notifications.text),
            Self::Rows(key) => match key {
                Key::Autostart => reset!(sounds, use_24h),
                Key::Lyrics => reset!(lyrics, lyrics_pronunciation, lyrics_offset_ms),
                Key::MediaActivity => reset!(show_media_activity),
                Key::HudVolume => reset!(hud_volume, hud_power, hud_bluetooth),
                Key::FocusMin => reset!(pomodoro.focus_min, pomodoro.short_break_min, pomodoro.long_break_min, pomodoro.long_every),
                Key::AutoBreaks => reset!(pomodoro.auto_start_breaks, pomodoro.auto_start_focus),
                Key::AppFont => reset!(app_font, idle_style),
                Key::Glow => reset!(glow, glow_color, aura_color, aura_rgb, glow_speed, glow_width),
                Key::HoverDelay => reset!(hover_delay_ms, collapse_delay_ms, expanded_width),
                Key::Display => reset!(monitor, hide_in_fullscreen, game_stats, game_fps, game_temp, game_gpu, game_cpu, game_cpu_temp, game_ram, game_detect),
                Key::RememberPage => reset!(remember_page, start_page),
                Key::Tab(_) => reset!(hidden_tabs),
                Key::AutoPowerSaving => reset!(auto_power_saving, system_history),
                Key::WinV => dock!(win_v, alt_tab, number_keys),
                Key::Dock => reset!(dock, dock_options.replace_windows, dock_options.monitors, dock_options.monitor_apps),
                Key::DockEdge => dock!(edge, vertical_align, hide, hide_fullscreen, reserve_space),
                Key::DockFloating => dock!(floating, full_width, height, size, gap, icon_scale),
                Key::DockGlass => dock!(glass_blur, opacity, follow_theme, zoom, speed),
                Key::DockSyncPins => dock!(sync_windows_pins, apps, previews, badges),
                Key::DockStart => dock!(start, start_cat, start_logo, search),
                Key::DockTray => dock!(tray, sound, wheel_volume),
                Key::CheckUpdates => reset!(check_updates, download_updates),
                _ => return,
            },
        }
        st.cmd(Command::SaveSettings);
    }
}

fn draw_reset(ui: &mut Ui, st: &mut AppState, bi: usize, group: ResetGroup, r: Rect, pending: &mut Option<usize>) {
    let id = bi as u64;
    let label = match group {
        ResetGroup::Notifications => "Notification display",
        ResetGroup::Rows(Key::Autostart) => "Sound & clock",
        ResetGroup::Rows(Key::AppFont) => "Font & idle look",
        ResetGroup::Rows(Key::AutoPowerSaving) => "Power & history",
        ResetGroup::Rows(Key::CheckUpdates) => "Updates",
        _ => "",
    };
    if !label.is_empty() {
        ui.c.text(label, Rect::new(r.x + 2.0, r.y, r.w - 200.0, r.h),
            &TextStyle::footnote().weight(Weight::Semibold).color(palette::TEXT_DIM));
    }
    let right = Rect::new(r.right() - 80.0, r.y, 80.0, 23.0);
    if *pending == Some(bi) {
        let confirm = Rect::new(right.x - 120.0, r.y, 114.0, 23.0);
        if ui.pill(wid_n("settingswin.confirm", id), confirm, "Reset group", Some(Icon::Reset), PillStyle::Utility).clicked {
            group.apply(st);
            *pending = None;
            ui.request_repaint();
        }
        if ui.pill(wid_n("settingswin.cancel", id), right, "Cancel", None, PillStyle::Utility).clicked {
            *pending = None;
            ui.request_repaint();
        }
    } else if ui.pill(wid_n("settingswin.reset", id), right, "Reset", Some(Icon::Reset), PillStyle::Utility).clicked {
        *pending = Some(bi);
        ui.request_repaint();
    }
}

/// How tall a block is drawn.
fn block_h(st: &AppState, b: &Block) -> f32 {
    match b {
        Block::Group(title, items) => title.map_or(0.0, |_| GROUP_TITLE_H) + items.iter().map(row_h).sum::<f32>(),
        Block::Version => {
            if st.update.offer.is_some() {
                112.0
            } else {
                72.0
            }
        }
        Block::Themes => GROUP_TITLE_H + theme_cards_h(),
        Block::Notifications => crate::pages::notifications::settings_height(st) + 28.0,
        Block::Note(_) => 18.0,
    }
}

/// A group's card.
fn fill_group(ui: &mut Ui, r: Rect, color: Color) {
    ui.c.unthemed(|c| c.fill_rrect(r, GROUP_R, color));
}

/// Draw block `b` (the `bi`-th) from `at`'s top left, `at.w` wide; returns
/// where the next one starts.
#[allow(clippy::too_many_arguments)]
fn draw_block(ui: &mut Ui, st: &mut AppState, b: &Block, bi: usize, at: Rect, view: Rect, sf: &Surfaces, m: &mut Motion) -> f32 {
    let h = block_h(st, b);
    let r = Rect::new(at.x, at.y, at.w, h);
    let next = r.bottom() + GROUP_GAP;
    if visible(r.inset(-4.0, -4.0), view).is_none() {
        return next;
    }
    match b {
        Block::Group(title, items) => {
            let mut y = r.y;
            if let Some(t) = title {
                ui.c.text(t, Rect::new(r.x + 2.0, y, r.w, GROUP_TITLE_H - 6.0), &TextStyle::footnote().weight(Weight::Semibold).color(palette::TEXT_DIM));
                y += GROUP_TITLE_H;
            }
            let card = Rect::new(r.x, y, r.w, r.bottom() - y);
            fill_group(ui, card, sf.group);
            // Use one highlight per card. Its position follows the pointer across adjoining options.
            let key = wid_n("settingswin.hover", bi as u64);
            let mut offset = 0.0;
            let target = items.iter().find_map(|it| {
                let row = Rect::new(card.x, card.y + offset, card.w, row_h(it));
                offset += row.h;
                (visible(row, view).is_some_and(|hit| ui.hovered(hit)) && !matches!(it.ctl, Ctl::Switch(None))).then_some(row)
            });
            let alpha = m.fade(mkey(key, K_WASH), if target.is_some() { 1.0 } else { 0.0 }, WASH);
            let pos = mkey(key, K_Y);
            let size = mkey(key, K_W);
            if alpha > 0.0 {
                let (dy, h) = match target {
                    Some(row) => (row.y - card.y, row.h),
                    None => (m.vals.get(&pos).map_or(0.0, |v| v.0), m.vals.get(&size).map_or(0.0, |v| v.0)),
                };
                let y = m.slide(pos, dy, WASH);
                let height = m.slide(size, h, WASH);
                if alpha < 1.0 || y != dy || height != h { m.cover(card); }
                let wash = Rect::new(card.x, card.y + y, card.w, height).inset(3.0, 2.0);
                ui.c.fill_rrect(wash, 9.0, Color::white(0.065 * alpha));
            } else {
                m.vals.remove(&pos);
                m.vals.remove(&size);
            }
            let accent = st.accent;
            let px = 1.0 / ui.c.scale().max(0.5);
            for (i, it) in items.iter().enumerate() {
                let rh = row_h(it);
                let row = Rect::new(card.x, y, card.w, rh);
                if i > 0 {
                    ui.c.fill_rect(Rect::new(row.x + ROW_PAD, row.y, row.w - ROW_PAD, px), RULE);
                }
                if let Some(act) = draw_row(ui, it, (bi, i), row, view, accent, (i == 0, i + 1 == items.len()), m) {
                    apply(st, it.key, act);
                }
                y += rh;
            }
        }
        Block::Version => draw_version(ui, st, r, view, sf),
        Block::Themes => draw_themes(ui, st, r, view, sf, m),
        Block::Notifications => {
            fill_group(ui, r, sf.group);
            let first = ui.hits.len();
            crate::pages::notifications::draw_settings(ui, st, r.inset(ROW_PAD, 14.0));
            // Scroll clipping on the canvas alone leaves invisible buttons over search.
            for hit in &mut ui.hits[first..] {
                hit.rect = visible(hit.rect, view).unwrap_or_default();
            }
        }
        Block::Note(t) => ui.c.text(t, Rect::new(r.x + 2.0, r.y, r.w, r.h), &TextStyle::footnote().color(palette::TEXT_FAINT)),
    }
    next
}

/// One row: its label (and dim line), and its control. Returns what a
/// click did. `ends`: the row is the card's first, its last.
#[allow(clippy::too_many_arguments)]
fn draw_row(ui: &mut Ui, it: &Item, at: (usize, usize), row: Rect, view: Rect, accent: Color, ends: (bool, bool), m: &mut Motion) -> Option<Act> {
    let id = |what: &str| wid_n(&format!("settingswin.{what}.{}", at.0), at.1 as u64);
    let shown = visible(row, view);
    let whole = shown.is_some_and(|v| v.h >= row.h - 0.5);
    let inner = row.inset(ROW_PAD, 0.0);
    let mut act = None;
    // The control's room at the right end.
    let ctl_w = match &it.ctl {
        Ctl::Switch(_) => SWITCH_W,
        Ctl::Choice(names, _) => picker_width(ui, names),
        Ctl::Stepper(_) => 2.0 * STEP_BTN + if it.key == Key::AppFont { 148.0 } else { STEP_VALUE_W },
        Ctl::Button(label) => ui.pill_width(label, true, true),
        Ctl::Rgb(_) => inner.w,
    };
    let ctl_x = inner.right() - ctl_w;
    match &it.ctl {
        Ctl::Switch(on) => {
            // The whole row toggles, as on the island's Settings page.
            let rid = id("row");
            let (resp, fx) = match (on, shown) {
                (Some(_), Some(hit)) => ui.action(rid, hit),
                _ => Default::default(),
            };
            let to = if resp.pressed { 0.04 } else { 0.0 };
            let wash = m.fade(mkey(rid, K_WASH), to, WASH);
            if wash != to {
                m.cover(row);
            }
            if wash > 0.0 {
                fill_row(ui, row, Color::white(wash), ends);
            }
            if resp.clicked {
                act = Some(Act::Toggle);
            }
            // The knob slides and the track takes the colour as it goes.
            let to = if *on == Some(true) { 1.0 } else { 0.0 };
            let k = m.fade(mkey(rid, K_ON), to, SWITCHING);
            let sw = Rect::new(ctl_x, row.center().y - SWITCH_H / 2.0, SWITCH_W, SWITCH_H);
            if k != to {
                m.cover(sw.inset(-1.0, -1.0));
            }
            let alpha = if on.is_some() { 1.0 } else { 0.5 };
            ui.c.with_alpha(alpha, |c| crate::pages::settings::draw_switch_at(c, sw, k, accent, fx.depth));
        }
        Ctl::Choice(names, sel) => {
            let y = row.center().y - PICKER_H / 2.0;
            if let Some(i) = picker_glide(ui, m, &format!("settingswin.pick.{}.{}", at.0, at.1), ctl_x, y, names, *sel, whole) {
                act = Some(Act::Pick(i));
            }
        }
        Ctl::Stepper(value) => {
            let cy = row.center().y;
            let minus = Rect::new(ctl_x, cy - STEP_BTN / 2.0, STEP_BTN, STEP_BTN);
            let plus = Rect::new(inner.right() - STEP_BTN, cy - STEP_BTN / 2.0, STEP_BTN, STEP_BTN);
            for (r, icon, d, what) in [(minus, Icon::Minus, -1, "minus"), (plus, Icon::Plus, 1, "plus")] {
                let bid = id(what);
                let (resp, fx) = match visible(r, view) {
                    Some(hit) => ui.action(bid, hit),
                    None => Default::default(),
                };
                let fill = fx.tint(palette::SURFACE, palette::SURFACE_HOVER, palette::SURFACE_PRESSED);
                ui.c.fill_circle(r.center(), STEP_BTN / 2.0 - fx.depth, fill);
                let glyph = fx.icon(Rect::from_center(r.center(), 12.0, 12.0));
                if it.key == Key::AppFont {
                    let p = r.center();
                    let dx = d as f32 * glyph.w / 6.0;
                    for dy in [-glyph.h / 3.0, glyph.h / 3.0] {
                        ui.c.line(Point::new(p.x - dx, p.y + dy), Point::new(p.x + dx, p.y), palette::TEXT, 1.6);
                    }
                } else {
                    ui.c.icon(icon, glyph, palette::TEXT);
                }
                if resp.hovered {
                    let hint = match (it.key, d) {
                        (Key::AppFont | Key::StartPage, -1) => "Previous",
                        (Key::AppFont | Key::StartPage, _) => "Next",
                        (_, -1) => "Decrease",
                        _ => "Increase",
                    };
                    let tip = Rect::new(ctl_x - 78.0, cy - 10.0, 76.0, 20.0);
                    ui.c.fill_rrect(tip, 6.0, palette::SURFACE);
                    ui.c.text(hint, tip, &TextStyle::footnote().center());
                }
                if resp.clicked {
                    act = Some(Act::Step(d));
                }
            }
            let vr = Rect::new(minus.right(), row.y, plus.x - minus.right(), row.h);
            ui.c.text(value, vr, &TextStyle::body().weight(Weight::Semibold).tabular().center());
        }
        Ctl::Rgb(rgb) => return rgb_sliders(ui, inner, view, &it.label, *rgb),
        Ctl::Button(label) => {
            let r = Rect::new(ctl_x, row.center().y - PILL_SMALL / 2.0, ctl_w, PILL_SMALL);
            let clicked = match visible(r, view).filter(|v| v.h >= r.h - 0.5) {
                Some(_) => ui.pill(id("button"), r, label, Some(Icon::Open), PillStyle::Utility).clicked,
                None => {
                    let mut none = Input::default();
                    let mut no_hits = Vec::new();
                    let mut ghost = Ui::new(&mut *ui.c, &mut none, &mut no_hits, 0.0);
                    ghost.pill(0, r, label, Some(Icon::Open), PillStyle::Utility);
                    false
                }
            };
            if clicked {
                act = Some(Act::Press);
            }
        }
    }
    // The label, and the dim line under it.
    let tw = (ctl_x - 16.0 - inner.x).max(0.0);
    match &it.sub {
        Some(sub) => {
            let cy = row.center().y;
            ui.c.text(&it.label, Rect::new(inner.x, cy - 19.0, tw, 19.0), &TextStyle::body());
            ui.c.text(sub, Rect::new(inner.x, cy + 1.0, tw, 17.0), &TextStyle::footnote().color(palette::TEXT_DIM));
        }
        None => ui.c.text(&it.label, Rect::new(inner.x, row.y, tw, row.h), &TextStyle::body()),
    }
    act
}

/// Preview locally during a drag. Save once, including releases beyond the track.
fn rgb_sliders(ui: &mut Ui, inner: Rect, view: Rect, label: &str, mut rgb: [u8; 3]) -> Option<Act> {
    let mut changed = false;
    let text = TextStyle::footnote().weight(Weight::Semibold).tabular();
    for (i, (channel, tint)) in [("R", 0xFF606C), ("G", 0x4ECB8C), ("B", 0x549BFF)].into_iter().enumerate() {
        let cy = inner.center().y + (i as f32 - 1.0) * 27.0;
        let track = Rect::new(inner.x + 196.0, cy - 2.0, inner.w - 242.0, 4.0);
        let id = wid_n("settingswin.aura", i as u64);
        let live = visible(track.inset(0.0, -6.0), view).is_some_and(|r| r.h >= track.h + 11.5);
        let scrub = ui.slider(id, track, rgb[i] as f32 / 255.0, Color::hex(tint), live);
        if let Some(p) = scrub.released.or(scrub.held) {
            let value = (p * 255.0).round() as u8;
            changed |= scrub.released.is_some() && value != rgb[i];
            rgb[i] = value;
        }
        ui.c.text(channel, Rect::new(track.x - 24.0, cy - 10.0, 16.0, 20.0), &text);
        ui.c.text(&rgb[i].to_string(), Rect::new(track.right() + 14.0, cy - 10.0, 32.0, 20.0), &text);
    }
    let [r, g, b] = rgb;
    let hex = u32::from_be_bytes([0, r, g, b]);
    let cy = inner.center().y;
    ui.c.text(label, Rect::new(inner.x, cy - 24.0, 150.0, 19.0), &TextStyle::body());
    let chip = Rect::new(inner.x, cy + 3.0, 28.0, 18.0);
    ui.c.unthemed(|c| c.fill_rrect(chip, 5.0, Color::hex(hex)));
    ui.c.stroke_rrect(chip, 5.0, palette::TEXT_DIM, 1.0);
    ui.c.text(&format!("#{hex:06X}"), Rect::new(chip.right() + 8.0, cy + 2.0, 90.0, 20.0), &text);
    changed.then_some(Act::Rgb(rgb))
}

/// The island's picker (choices side by side in a track, the chosen one
/// lifted) with the lift gliding to the choice picked. `live`: it takes
/// clicks (not while partly scrolled away). Returns the choice clicked.
#[allow(clippy::too_many_arguments)]
fn picker_glide(ui: &mut Ui, m: &mut Motion, id: &str, x: f32, y: f32, names: &[&str], sel: Option<usize>, live: bool) -> Option<usize> {
    let st = TextStyle::footnote().weight(Weight::Semibold);
    let h = PICKER_H;
    let inner_h = h - 2.0 * SEG_INSET;
    let mut cx = x + SEG_INSET;
    let cells: Vec<Rect> = names
        .iter()
        .map(|n| {
            let w = (2.0 * SEG_PAD + ui.c.measure(n, &st, 300.0).0).ceil();
            let cell = Rect::new(cx, y + SEG_INSET, w, inner_h);
            cx += w;
            cell
        })
        .collect();
    ui.c.fill_rrect(Rect::new(x, y, cx + SEG_INSET - x, h), h / 2.0, palette::SURFACE);
    let base = wid(id);
    // The lift, under the names.
    let track = Rect::new(x, y, cx + SEG_INSET - x, h);
    if let Some(cell) = sel.and_then(|s| cells.get(s)) {
        let lx = m.slide(mkey(base, K_X), cell.x - x, SLIDE);
        let lw = m.slide(mkey(base, K_W), cell.w, SLIDE);
        if lx != cell.x - x || lw != cell.w {
            m.cover(track);
        }
        ui.c.fill_rrect(Rect::new(x + lx, cell.y, lw, inner_h), inner_h / 2.0, Color::white(0.16));
    }
    let mut picked = None;
    for (i, (name, cell)) in names.iter().zip(&cells).enumerate() {
        let cid = wid_n(id, i as u64);
        let chosen = sel == Some(i);
        let resp = if live && !chosen { ui.button(cid, Rect::new(cell.x, y, cell.w, h)) } else { Default::default() };
        if resp.clicked {
            picked = Some(i);
        }
        let to = if resp.pressed { 0.10 } else if resp.hovered { 0.06 } else { 0.0 };
        let wash = m.fade(mkey(cid, K_WASH), to, WASH);
        if wash > 0.0 {
            ui.c.fill_rrect(*cell, inner_h / 2.0, Color::white(wash));
        }
        let lit_to = if chosen || resp.hovered || resp.pressed { 1.0 } else { 0.0 };
        let lit = m.fade(mkey(cid, K_LIT), lit_to, WASH);
        if wash != to || lit != lit_to {
            m.cover(*cell);
        }
        ui.c.text(name, *cell, &st.color(Color::lerp(palette::TEXT_DIM, palette::TEXT, lit)).center());
    }
    picked
}

/// A row's hover wash, rounded where the row meets the card's corners.
fn fill_row(ui: &mut Ui, row: Rect, c: Color, (first, last): (bool, bool)) {
    if !(first || last) {
        ui.c.fill_rect(row, c);
        return;
    }
    ui.c.clip(row);
    let top = if first { row.y } else { row.y - GROUP_R };
    let bottom = if last { row.bottom() } else { row.bottom() + GROUP_R };
    ui.c.fill_rrect(Rect::new(row.x, top, row.w, bottom - top), GROUP_R, c);
    ui.c.unclip();
}

/// The version card: Oyen's tile, "Oyenza Studio" and this version, and
/// Check now; with a later version out, what it brings and how to get it
/// (the island's Update sheet does the same).
fn draw_version(ui: &mut Ui, st: &mut AppState, r: Rect, view: Rect, sf: &Surfaces) {
    fill_group(ui, r, sf.group);
    let head = Rect::new(r.x + ROW_PAD, r.y, r.w - 2.0 * ROW_PAD, 72.0);
    let cy = head.center().y;
    crate::oyen::app_icon(ui.c, Point::new(head.x + 20.0, cy), 40.0);
    let tx = head.x + 54.0;
    let clickable = visible(r, view).is_some_and(|v| v.h >= r.h - 0.5);
    let check = clickable.then(|| crate::pages::settings::check_slot(ui, st, head)).flatten();
    let right = check.map_or(head.right(), |b| b.x - 12.0);
    ui.c.text("Oyenza Studio", Rect::new(tx, cy - 20.0, (right - tx).max(0.0), 22.0), &TextStyle::headline());
    ui.c.text(&format!("Version {VERSION}"), Rect::new(tx, cy + 2.0, (right - tx).max(0.0), 17.0), &TextStyle::footnote().color(palette::TEXT_DIM));
    if let Some(b) = check {
        crate::pages::settings::draw_check(ui, st, b);
    }
    let Some(rel) = st.update.offer.clone() else { return };
    let px = 1.0 / ui.c.scale().max(0.5);
    let row = Rect::new(head.x, head.bottom(), head.w, r.bottom() - head.bottom());
    ui.c.fill_rect(Rect::new(row.x, row.y, row.w, px), RULE);
    let accent = st.accent;
    let buttons = [
        Some((st.update.phase.action().0, Command::Update, PillStyle::Primary(accent))),
        Some(("What's new", Command::OpenUrl(rel.notes()), PillStyle::Utility)),
        st.update.setup_path.as_ref().map(|path| ("Show file", Command::RevealPath(path.clone()), PillStyle::Utility)),
    ];
    let mut x = row.right();
    let by = row.center().y - PILL_SMALL / 2.0;
    let mut picked = None;
    for (i, button) in buttons.into_iter().enumerate().rev() {
        let Some((label, cmd, style)) = button else { continue };
        let w = ui.pill_width(label, false, true);
        x -= w;
        let b = Rect::new(x, by, w, PILL_SMALL);
        x -= PILL_GAP;
        let clicked = if clickable {
            ui.pill(wid_n("settingswin.update", i as u64), b, label, None, style).clicked
        } else {
            let mut none = Input::default();
            let mut no_hits = Vec::new();
            Ui::new(&mut *ui.c, &mut none, &mut no_hits, 0.0).pill(0, b, label, None, style);
            false
        };
        if clicked {
            picked = Some(cmd);
        }
    }
    let tw = (x - 12.0 - row.x).max(0.0);
    let cy = row.center().y;
    crate::activities::text_with_dim(ui, "Update available", &rel.version, Rect::new(row.x, cy - 19.0, tw, 19.0), TextStyle::body().weight(Weight::Semibold));
    ui.c.text(&rel.headline, Rect::new(row.x, cy + 1.0, tw, 17.0), &TextStyle::footnote().color(palette::TEXT_DIM));
    if let Some(c) = picked {
        st.cmd(c);
    }
}

/// How tall the theme cards are together: as many rows as they fill.
fn theme_cards_h() -> f32 {
    let rows = THEMES.len().div_ceil(THEME_COLS) as f32;
    rows * THEME_CARD_H + (rows - 1.0).max(0.0) * THEME_GAP
}

/// The `i`-th theme's card in the block `r` (under its caption): rows of
/// [`THEME_COLS`] from the left, the last row as far as the themes go.
fn theme_card(r: Rect, i: usize) -> Rect {
    let cols = THEME_COLS as f32;
    let w = ((r.w - (cols - 1.0) * THEME_GAP) / cols).floor();
    let (row, col) = ((i / THEME_COLS) as f32, (i % THEME_COLS) as f32);
    Rect::new(r.x + col * (w + THEME_GAP), r.y + GROUP_TITLE_H + row * (THEME_CARD_H + THEME_GAP), w, THEME_CARD_H)
}

/// The themes, a card each, three to a row: a small screen with the island
/// on it as the theme draws it, the name and a line. The ring and the tick
/// fade to the theme picked.
fn draw_themes(ui: &mut Ui, st: &mut AppState, r: Rect, view: Rect, sf: &Surfaces, m: &mut Motion) {
    ui.c.text("Theme", Rect::new(r.x + 2.0, r.y, r.w, GROUP_TITLE_H - 6.0), &TextStyle::footnote().weight(Weight::Semibold).color(palette::TEXT_DIM));
    let accent = st.accent;
    let mut picked = None;
    for (i, (theme, name, line)) in THEMES.iter().enumerate() {
        let c = theme_card(r, i);
        let id = wid_n("settingswin.theme", i as u64);
        let resp = match visible(c, view) {
            Some(hit) => ui.button(id, hit),
            None => Default::default(),
        };
        let on = st.settings.theme == *theme;
        fill_group(ui, c, sf.group);
        let lit_to = if resp.pressed { 1.0 } else if resp.hovered { 0.6 } else { 0.0 };
        let lit = m.fade(mkey(id, K_WASH), lit_to, WASH);
        if lit > 0.0 {
            let over = if lit > 0.6 { sf.group_press } else { sf.group_hover };
            ui.c.unthemed(|cv| cv.fill_rrect(c, GROUP_R, over.mul_alpha((lit / 0.6).min(1.0))));
        }
        let ring_to = if on { 1.0 } else { 0.0 };
        let ring = m.fade(mkey(id, K_ON), ring_to, SWITCHING);
        if lit != lit_to || ring != ring_to {
            m.cover(c.inset(-2.0, -2.0));
        }
        if ring > 0.0 {
            ui.c.stroke_rrect(c.inset(1.0, 1.0), GROUP_R - 1.0, accent.mul_alpha(ring), 2.0);
        }
        let screen = Rect::new(c.x + 10.0, c.y + 8.0, c.w - 20.0, THEME_PREVIEW_H);
        ui.c.unthemed(|cv| draw_theme_preview(cv, *theme, screen));
        let tx = c.x + 12.0;
        let ty = screen.bottom() + 4.0;
        let tw = c.w - 24.0 - if on { 20.0 } else { 0.0 };
        ui.c.text(name, Rect::new(tx, ty, tw, 19.0), &TextStyle::body().weight(Weight::Semibold));
        let line_w = if crate::fonts::current(None).is_some() { c.w - 24.0 } else { THEME_LINE_W };
        ui.c.text(line, Rect::new(tx, ty + 20.0, line_w, 34.0), &TextStyle::footnote().color(palette::TEXT_DIM).wrap().top());
        if ring > 0.0 {
            let dot = Point::new(c.right() - 20.0, ty + 9.5);
            ui.c.with_alpha(ring, |cv| {
                cv.fill_circle(dot, 8.0, accent);
                cv.icon(Icon::Check, Rect::from_center(dot, 10.0, 10.0), palette::ON_ACCENT);
            });
        }
        if resp.clicked {
            picked = Some(*theme);
        }
    }
    if let Some(t) = picked.filter(|t| *t != st.settings.theme) {
        st.settings.theme = t;
        st.cmd(Command::SaveSettings);
    }
}

thread_local! {
    /// The Diorama card's picture and the scale (pixels per DIP) it was
    /// painted for: painted when the card first shows, kept while the
    /// window is open ([`View`]'s drop lets it go).
    static DIORAMA_KEPT: RefCell<Option<(f32, Image)>> = const { RefCell::new(None) };
}

/// The Diorama card's picture for a canvas of `scale` pixels per DIP: the
/// theme's resting pill at [`DIORAMA_MOMENT`], at its own size (a smaller
/// copy would smear its pixels and the time in its sky).
fn diorama_picture(scale: f32) -> studio_diorama::Picture {
    let (w, h) = (DIORAMA_CARD_W, studio_diorama::H);
    studio_diorama::render(&DIORAMA_MOMENT, &studio_diorama::View { w, h, rest_w: w, rest_h: h, scale })
}

/// That picture as an image, painted once for a scale and kept. With it
/// comes the painting it took the place of (the window moved to a screen of
/// another scale), for the canvas to let go of.
fn diorama_image(scale: f32) -> (Image, Option<Image>) {
    DIORAMA_KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        if let Some((_, image)) = kept.as_ref().filter(|(s, _)| *s == scale) {
            return (image.clone(), None);
        }
        let p = diorama_picture(scale);
        let image = ImageData::new(p.w, p.h, p.bgra);
        let old = kept.replace((scale, image.clone())).map(|(_, old)| old);
        (image, old)
    })
}

/// Where the Diorama card's picture goes on its little `screen`: centred,
/// floating [`DIORAMA_FLOAT`] below the top edge, on whole pixels and
/// exactly as large as its `px` pixels are at `scale`. So it is drawn pixel
/// for pixel: `Canvas::image` fills its rect, and a rect of another shape
/// would crop the picture.
fn diorama_spot(screen: Rect, px: (u32, u32), scale: f32) -> Rect {
    let s = scale.max(0.25);
    let snap = |v: f32| (v * s).round() / s;
    let (w, h) = (px.0 as f32 / s, px.1 as f32 / s);
    Rect::new(snap(screen.center().x - w / 2.0), snap(screen.y + DIORAMA_FLOAT), w, h)
}

/// A theme's island on a small screen: hanging from its top edge, glass,
/// with Oyen's eyes, floating below it, or floating there as Diorama's
/// picture. Drawn as it is, in either mode.
fn draw_theme_preview(c: &mut Canvas, theme: Theme, screen: Rect) {
    c.clip(screen);
    c.fill_rrect(screen, 7.0, WALLPAPER);
    c.fill_rrect(Rect::new(screen.x, screen.y + screen.h * 0.55, screen.w, screen.h), 7.0, Color::hex(0x56679C));
    let cx = screen.center().x;
    let clock = TextStyle::caption().weight(Weight::Semibold).tabular().center();
    match theme {
        Theme::Classic | Theme::Oyen | Theme::Glass | Theme::Minimal | Theme::Sakura | Theme::Noel | Theme::Kuromi | Theme::Honey => {
            let season = crate::seasonal::Season::of(theme);
            let body = if season == crate::seasonal::Season::None {
                Rect::new(cx - 34.0, screen.y, 68.0, 20.0)
            } else {
                Rect::new(cx - 52.0, screen.y, 104.0, 24.0)
            };
            let (fill, border) = match theme {
                Theme::Glass => (Color::white(0.30), Some(Color::white(0.45))),
                Theme::Minimal => (Color::hex(0x161618), Some(Color::white(0.10))),
                Theme::Classic | Theme::Oyen => (palette::ISLAND, None),
                _ => {
                    let look = poni_core::look::of(theme);
                    (look.ground, Some(look.border))
                }
            };
            c.notch(body, 9.0, 5.0, fill, border);
            if season != crate::seasonal::Season::None {
                season.fall(c, body, 9.0, 1.25);
                let (frame, _) = crate::oyen::rest(None, false, None);
                crate::oyen::peek(c, &frame, body.x + 17.0, body.bottom() - 3.0, 18.0, body.y + 1.0, season);
                let rail = Rect::new(screen.x + 12.0, screen.bottom() - 15.0, screen.w - 24.0, 10.0);
                c.fill_rrect(rail, 5.0, fill);
                season.cap(c, rail, 5.0, |_| rail.y);
            }
            if theme == Theme::Oyen {
                // Oyen's eyes peek over the island's edge.
                for dx in [-6.0, 6.0] {
                    c.fill_rrect(Rect::from_center(Point::new(cx + dx, body.center().y), 5.0, 8.0), 2.5, palette::ORANGE);
                }
            } else {
                c.text("10:08", body, &clock.color(palette::TEXT));
            }
        }
        Theme::Pill => {
            let body = Rect::new(cx - 36.0, screen.y + THEME_FLOAT, 72.0, 20.0);
            c.fill_rrect(body.offset(0.0, 2.0), 10.0, Color::black(0.25));
            c.fill_rrect(body, 10.0, palette::ISLAND);
            c.text("10:08", body, &clock.color(palette::TEXT));
        }
        Theme::Diorama => {
            // The picture itself, with the time in its sky.
            let scale = c.scale();
            let (image, old) = diorama_image(scale);
            if let Some(old) = old {
                c.forget_image(&old);
            }
            let body = diorama_spot(screen, (image.width, image.height), scale);
            c.fill_rrect(body.offset(0.0, 2.0), body.h / 2.0, Color::black(0.25));
            c.image_exact(&image, body, body.h / 2.0);
        }
    }
    c.unclip();
}

#[cfg(test)]
mod tests {
    use super::*;
    use poni_core::settings::Settings;
    use poni_core::store::Store;

    fn state() -> AppState {
        AppState::new(Settings::default(), Store::default())
    }

    fn rows(section: Section, st: &AppState) -> Vec<Item> {
        blocks(section, st)
            .into_iter()
            .flat_map(|b| match b {
                Block::Group(_, items) => items,
                _ => Vec::new(),
            })
            .collect()
    }

    fn row(section: Section, st: &AppState, key: Key) -> Option<Item> {
        rows(section, st).into_iter().find(|i| i.key == key)
    }

    #[test]
    fn switching_lights_keeps_custom_rgb_and_the_previous_solid_colour() {
        let mut st = state();
        st.settings.glow_color = GlowColor::Pink;
        let pick = |st: &mut AppState, key, v| apply(st, key, Act::Pick(v));
        pick(&mut st, Key::Glow, chosen(&GLOW_STYLES, GlowStyle::Aura).unwrap());
        assert!(row(Section::Appearance, &st, Key::GlowColor).is_none());
        assert_eq!(row(Section::Appearance, &st, Key::GlowWidth).unwrap().label, "Aura spread");
        assert!(row(Section::Appearance, &st, Key::AuraRgb).is_none());
        pick(&mut st, Key::AuraPalette, chosen(&AURA_COLORS, AuraColor::Custom).unwrap());
        st.cmds.clear();
        apply(&mut st, Key::AuraRgb, Act::Rgb([0, 127, 255]));
        assert!(matches!(st.cmds.as_slice(), [Command::SaveSettings]));
        pick(&mut st, Key::Glow, 1);
        assert_eq!(st.settings.glow_color, GlowColor::Pink);
        assert!(row(Section::Appearance, &st, Key::AuraPalette).is_none());
        pick(&mut st, Key::Glow, chosen(&GLOW_STYLES, GlowStyle::Aura).unwrap());
        assert_eq!(row(Section::Appearance, &st, Key::AuraRgb).unwrap().ctl, Ctl::Rgb([0, 127, 255]));
    }

    #[test]
    #[ignore = "requires the Windows software renderer"]
    fn settings_search_toggle_and_escape_at_four_scales() {
        use crate::ui::KeyInput;
        use windows::Win32::Foundation::{HWND, RECT};
        for dpi in [96, 120, 144, 192] {
            let mut st = state();
            let mut view = View::new(Section::General);
            let mut gfx = crate::gfx::Gfx::new(dpi as f32, HWND::default()).unwrap().software_only();
            let bounds = RECT { left: 0, top: 0, right: 900 * dpi / 96, bottom: 500 * dpi / 96 };
            gfx.set_surface(bounds.right, bounds.bottom).unwrap();
            let mut paint = |view: &mut View, st: &mut AppState, now| {
                let mut canvas = gfx.begin(bounds).unwrap();
                let frame = Frame { card: Rect::new(24.0, 24.0, CARD_W, 440.0), own_chrome: true, top: 0.0, still: true };
                view.draw(&mut canvas, st, now, frame, false);
                gfx.end().unwrap();
            };
            paint(&mut view, &mut st, 0.0);
            let click = |v: &mut View, id| {
                let p = v.hit_rect(id).unwrap().center();
                assert_eq!(v.hit_at(p).unwrap().id, id);
                v.press(p);
                v.release(p);
            };
            let setup = r"C:\Test\LocalCache\Local\Poni\fork-updates\Oyenza-Studio-0.2.36-Setup.exe";
            st.update.offer = Some(poni_core::update::Release {
                name: "Oyenza-Studio-0.2.36-Setup.exe".into(), headline: "Windows x64".into(),
                version: "0.2.36".into(), size: 1, sha256: String::new(),
            });
            st.update.setup_path = Some(setup.into());
            st.update.phase = crate::updates::Phase::Ready;
            paint(&mut view, &mut st, 0.01);
            click(&mut view, wid_n("settingswin.update", 2));
            paint(&mut view, &mut st, 0.02);
            assert_eq!(st.cmds.pop(), Some(Command::RevealPath(setup.into())));
            st.update = Default::default();
            paint(&mut view, &mut st, 0.03);
            click(&mut view, wid("settingswin.search"));
            paint(&mut view, &mut st, 0.1);
            view.input.keys.extend("automatic power".chars().map(KeyInput::Char));
            paint(&mut view, &mut st, 0.2);
            assert_eq!(view.query, "automatic power");
            click(&mut view, wid_n("settingswin.row.0", 0));
            paint(&mut view, &mut st, 0.3);
            assert!(st.settings.auto_power_saving);
            view.input.keys.push(KeyInput::Escape);
            paint(&mut view, &mut st, 0.4);
            assert!(view.query.is_empty() && view.input.focused.is_none());
            click(&mut view, nav_id(&st, Section::Backup).unwrap());
            paint(&mut view, &mut st, 0.5);
            assert_eq!(view.section, Section::Backup);
            view.show_section(Section::Performance);
            paint(&mut view, &mut st, 0.6);
            click(&mut view, wid_n("settingswin.reset", 0));
            paint(&mut view, &mut st, 0.7);
            paint(&mut view, &mut st, 0.71);
            assert!(st.settings.auto_power_saving);
            click(&mut view, wid_n("settingswin.cancel", 0));
            paint(&mut view, &mut st, 0.8);
            assert!(view.scroll.reset.is_none() && st.settings.auto_power_saving);
            click(&mut view, wid_n("settingswin.reset", 0));
            paint(&mut view, &mut st, 0.9);
            paint(&mut view, &mut st, 0.91);
            click(&mut view, wid_n("settingswin.confirm", 0));
            paint(&mut view, &mut st, 1.0);
            assert_eq!(st.settings.auto_power_saving, Settings::default().auto_power_saving);
            assert!(view.scroll.reset.is_none());
        }
    }

    #[test]
    fn every_visible_reset_saves_once() {
        let mut st = state();
        for section in Section::ALL {
            for block in blocks(section, &st) {
                if let Some(reset) = ResetGroup::for_block(&block) {
                    reset.apply(&mut st);
                    assert_eq!(st.cmds, [Command::SaveSettings], "{section:?} {block:?}");
                    st.cmds.clear();
                }
            }
        }
    }

    #[test]
    fn reset_keeps_personal_layout_and_other_groups() {
        let mut st = state();
        st.settings.dock_options.tray_slots = vec!["app".into()];
        st.settings.dock_options.pins = Some(vec!["test".into()]);
        st.settings.dock_options.size = 71;
        st.settings.dock_options.opacity = 31;
        st.settings.notifications.cleared.push((42, 10));
        ResetGroup::Rows(Key::DockFloating).apply(&mut st);
        assert_eq!(st.settings.dock_options.size, Settings::default().dock_options.size);
        assert_eq!(st.settings.dock_options.opacity, 31);
        ResetGroup::Rows(Key::DockTray).apply(&mut st);
        ResetGroup::Notifications.apply(&mut st);
        assert_eq!(st.settings.dock_options.tray_slots, ["app"]);
        assert_eq!(st.settings.dock_options.pins.unwrap(), ["test"]);
        assert_eq!(st.settings.notifications.cleared, [(42, 10)]);
    }

    #[test]
    fn settings_search_matches_words_across_groups_and_keeps_the_control() {
        let st = state();
        for (word, key) in [("POWER automatic", Key::AutoPowerSaving), ("clipboard shortcuts", Key::WinV), ("backup JSON", Key::ExportSettings), ("Taskbar opacity", Key::DockOpacity), ("hidden items", Key::DockTray), ("tự ẩn", Key::DockAutoHide), ("phong chu", Key::AppFont)] {
            assert!(search_blocks(&st, word).iter().any(|b| matches!(b, Block::Group(_, rows) if rows.iter().any(|it| it.key == key))), "{word}");
        }
        assert!(matches!(search_blocks(&st, "xyzzy").as_slice(), [Block::Note(_)]));
    }

    #[test]
    fn every_setting_the_window_has_saves_through_the_app() {
        let mut st = state();
        for s in Section::ALL {
            for it in rows(s, &st) {
                st.cmds.clear();
                let act = match it.ctl {
                    Ctl::Switch(_) => Act::Toggle,
                    Ctl::Choice(..) => Act::Pick(0),
                    Ctl::Stepper(_) => Act::Step(1),
                    Ctl::Button(_) => Act::Press,
                    Ctl::Rgb(rgb) => Act::Rgb(rgb),
                };
                apply(&mut st, it.key, act);
                let saved = st.cmds.iter().any(|c| matches!(c, Command::SaveSettings));
                let opens = st.cmds.iter().any(|c| matches!(c, Command::OpenPath(_) | Command::OpenUrl(_)));
                match it.key {
                    // Start with Windows waits for its reading; the buttons open things.
                    Key::Autostart => assert!(st.cmds.is_empty()),
                    Key::ExportSettings => assert_eq!(st.cmds, [Command::ExportSettings]),
                    Key::RestoreSettings => assert_eq!(st.cmds, [Command::RestoreSettings]),
                    Key::SettingsFile | Key::DataFolder | Key::ReleaseNotes | Key::LyricsCredit => assert!(opens, "{:?}", it.key),
                    _ => assert!(saved, "{:?} didn't save", it.key),
                }
            }
        }
    }

    #[test]
    fn prayer_times_picks_kemenag_or_muhammadiyah() {
        let mut st = state();
        let row = |st: &AppState| blocks(Section::Prayer, st).into_iter().find_map(|b| match b {
            Block::Group(_, items) => items.into_iter().find(|i| i.key == Key::PrayerCalendar),
            _ => None,
        });
        assert_eq!(row(&st).map(|i| i.ctl), Some(Ctl::Choice(vec!["Kemenag", "Muhammadiyah (KHGT)"], Some(0))));
        apply(&mut st, Key::PrayerCalendar, Act::Pick(1));
        assert_eq!(st.settings.prayer.follow, PrayerFollow::Muhammadiyah);
        assert_eq!(row(&st).map(|i| i.ctl), Some(Ctl::Choice(vec!["Kemenag", "Muhammadiyah (KHGT)"], Some(1))));
        apply(&mut st, Key::PrayerCalendar, Act::Pick(0));
        assert_eq!(st.settings.prayer.follow, PrayerFollow::Kemenag);
    }

    #[test]
    fn steppers_stay_in_range() {
        let mut st = state();
        for _ in 0..100 {
            apply(&mut st, Key::Width, Act::Step(1));
            apply(&mut st, Key::FocusMin, Act::Step(1));
            apply(&mut st, Key::LongEvery, Act::Step(1));
            apply(&mut st, Key::AiNear, Act::Step(1));
            apply(&mut st, Key::LyricsOffset, Act::Step(1));
        }
        let s = &st.settings;
        assert_eq!((s.expanded_width, s.pomodoro.focus_min, s.pomodoro.long_every, s.usage.near_pct, s.lyrics_offset_ms), (900.0, 180, 12, 95, -5000));
        for _ in 0..100 {
            apply(&mut st, Key::Width, Act::Step(-1));
            apply(&mut st, Key::FocusMin, Act::Step(-1));
            apply(&mut st, Key::PrayerCountdown, Act::Step(-1));
        }
        let s = &st.settings;
        assert_eq!((s.expanded_width, s.pomodoro.focus_min, s.prayer.remind_before_min), (480.0, 1, 0));
        // Minutes go by five, and by one below five.
        assert_eq!((step_min(25, -1, 1, 180), step_min(5, -1, 1, 180), step_min(3, 1, 1, 180), step_min(5, 1, 1, 180)), (20, 4, 4, 10));
    }

    #[test]
    fn automatic_savings_follow_power_and_games_without_disabling_the_overlay() {
        let mut st = state();
        st.power.has_battery = true;
        st.power.on_ac = false;
        assert!(!st.saving_effects());
        apply(&mut st, Key::AutoPowerSaving, Act::Toggle);
        assert_eq!(row(Section::Performance, &st, Key::AutoPowerSaving).unwrap().ctl, Ctl::Switch(Some(true)));
        assert!(st.saving_effects());
        st.power.on_ac = true;
        assert!(!st.saving_effects());
        let awake = poni_core::sysmon::Rest { away: false, saver: false };
        st.game.detected = true;
        assert!(st.saving_effects());
        assert!(!st.game.should_read(awake));
        st.game.active = true;
        assert!(st.saving_effects() && st.game.should_read(awake));
        st.game.active = false;
        st.game.detected = false;
        assert!(!st.saving_effects());
        apply(&mut st, Key::AutoPowerSaving, Act::Toggle);
        st.power.saver = true;
        assert!(st.saving_effects());
    }

    #[test]
    fn delays_show_the_nearest_choice() {
        let mut st = state();
        let pick = |st: &AppState, k| match row(Section::Island, st, k).map(|i| i.ctl) {
            Some(Ctl::Choice(_, sel)) => sel,
            _ => None,
        };
        assert_eq!((pick(&st, Key::HoverDelay), pick(&st, Key::CloseDelay)), (Some(1), Some(0)));
        st.settings.hover_delay_ms = 2000;
        assert_eq!(pick(&st, Key::HoverDelay), Some(2));
        apply(&mut st, Key::HoverDelay, Act::Pick(0));
        assert_eq!(st.settings.hover_delay_ms, 120);
        // A pick past the list changes nothing.
        st.cmds.clear();
        apply(&mut st, Key::CloseDelay, Act::Pick(9));
        assert!(st.cmds.is_empty());
    }

    #[test]
    fn tabs_flip_and_the_start_page_cycles_through_the_tabs() {
        let mut st = state();
        apply(&mut st, Key::Tab(PageKind::Shelf), Act::Toggle);
        assert!(st.tab_hidden(PageKind::Shelf));
        apply(&mut st, Key::Tab(PageKind::Shelf), Act::Toggle);
        assert!(!st.tab_hidden(PageKind::Shelf));
        // Opens on shows only while the island doesn't open where it was left.
        assert!(row(Section::Tabs, &st, Key::StartPage).is_none());
        apply(&mut st, Key::RememberPage, Act::Toggle);
        assert!(row(Section::Tabs, &st, Key::StartPage).is_some());
        let pages = start_pages(&st);
        let at = pages.iter().position(|p| *p == PageKind::Media).unwrap();
        apply(&mut st, Key::StartPage, Act::Step(1));
        assert_eq!(st.settings.start_page, pages[at + 1].key());
        // Stepping back from the first page wraps to the last one.
        st.settings.start_page = pages[0].key().to_string();
        apply(&mut st, Key::StartPage, Act::Step(-1));
        assert_eq!(st.settings.start_page, pages[pages.len() - 1].key());
        assert!(!pages.contains(&PageKind::Addons) && !pages.contains(&PageKind::Settings));
    }

    #[test]
    fn notifications_switches_off_under_tabs_only_where_the_copy_can_read_them() {
        let mut st = state();
        let listed = |st: &AppState| row(Section::Tabs, st, Key::Tab(PageKind::Notifications)).is_some();
        assert!(listed(&st));
        st.notify_can = true;
        assert!(listed(&st) && st.notifications_on(), "on from the start in the Store copy");
        apply(&mut st, Key::Tab(PageKind::Notifications), Act::Toggle);
        assert!(!st.notifications_on() && st.cmds.iter().any(|c| matches!(c, Command::SaveSettings)));
        apply(&mut st, Key::Tab(PageKind::Notifications), Act::Toggle);
        assert!(st.notifications_on());
    }

    #[test]
    fn system_is_a_tab_and_its_history_follows_the_switch() {
        let mut st = state();
        let key = Key::Tab(PageKind::System);
        assert!(row(Section::Tabs, &st, key).is_some());
        assert!(!st.system_on() && !st.settings.system_history_on());
        apply(&mut st, key, Act::Toggle);
        assert!(st.system_on() && st.settings.system_history_on());
        assert!(start_pages(&st).contains(&PageKind::System));
        assert!(row(Section::Performance, &st, Key::SystemHistory).is_some());
        apply(&mut st, key, Act::Toggle);
        assert!(!st.system_on() && !st.settings.system_history_on());
        assert!(!start_pages(&st).contains(&PageKind::System));
        assert!(st.cmds.iter().any(|c| matches!(c, Command::SaveSettings)));
        assert!(!sections(&st).iter().any(|s| matches!(s.key(), "addons" | "ai" | "prayer" | "caffeine")));
    }

    fn with_caffeine() -> AppState {
        state()
    }

    #[test]
    fn caffeine_rows_apply_and_stay_in_range() {
        let mut st = with_caffeine();
        let steppers = [Key::CaffeineBedtime, Key::CaffeineHalfLife, Key::CaffeineBedLimit, Key::CaffeineDayLimit];
        let shown = |st: &AppState| -> Vec<String> {
            steppers
                .into_iter()
                .map(|k| match row(Section::Caffeine, st, k).map(|i| i.ctl) {
                    Some(Ctl::Stepper(v)) => v,
                    other => panic!("{k:?}: {other:?}"),
                })
                .collect()
        };
        assert_eq!(shown(&st), ["23:00", "5 h", "35 mg", "400 mg"]);
        // A step up: a quarter hour, the next half-life, 5 mg and 50 mg. Each saves.
        for k in steppers {
            st.cmds.clear();
            apply(&mut st, k, Act::Step(1));
            assert!(st.cmds.iter().any(|c| matches!(c, Command::SaveSettings)), "{k:?}");
        }
        assert_eq!(shown(&st), ["23:15", "5.5 h", "40 mg", "450 mg"]);
        // To their ends and no further.
        for _ in 0..100 {
            steppers.into_iter().for_each(|k| apply(&mut st, k, Act::Step(1)));
        }
        assert_eq!(shown(&st), ["03:00", "15 h", "80 mg", "1000 mg"]);
        let c = &st.settings.caffeine;
        assert_eq!((c.bedtime, c.half_life, c.bed_limit_mg, c.day_limit_mg), (3 * 60, 15.0, 80, 1000));
        for _ in 0..100 {
            steppers.into_iter().for_each(|k| apply(&mut st, k, Act::Step(-1)));
        }
        assert_eq!(shown(&st), ["20:00", "2 h", "10 mg", "100 mg"]);
        // Bedtime goes past midnight and back, kept as minutes after midnight.
        st.settings.caffeine.bedtime = 23 * 60 + 45;
        apply(&mut st, Key::CaffeineBedtime, Act::Step(1));
        assert_eq!((st.settings.caffeine.bedtime, shown(&st)[0].as_str()), (0, "00:00"));
        apply(&mut st, Key::CaffeineBedtime, Act::Step(1));
        assert_eq!(st.settings.caffeine.bedtime, 15);
        apply(&mut st, Key::CaffeineBedtime, Act::Step(-1));
        apply(&mut st, Key::CaffeineBedtime, Act::Step(-1));
        assert_eq!(st.settings.caffeine.bedtime, 23 * 60 + 45);
        // A value typed into the file goes to the next step that way, or
        // back into the rows' range.
        for (d, to) in [(1, 23 * 60 + 15), (-1, 23 * 60)] {
            st.settings.caffeine.bedtime = 23 * 60 + 7;
            apply(&mut st, Key::CaffeineBedtime, Act::Step(d));
            assert_eq!(st.settings.caffeine.bedtime, to);
        }
        st.settings.caffeine.bedtime = 12 * 60;
        apply(&mut st, Key::CaffeineBedtime, Act::Step(-1));
        assert_eq!(st.settings.caffeine.bedtime, 20 * 60);
        st.settings.caffeine.half_life = 5.2;
        apply(&mut st, Key::CaffeineHalfLife, Act::Step(1));
        assert_eq!(st.settings.caffeine.half_life, 5.5);
        st.settings.caffeine.half_life = f32::NAN;
        apply(&mut st, Key::CaffeineHalfLife, Act::Step(-1));
        assert_eq!(st.settings.caffeine.half_life, 4.5);
        st.settings.caffeine.bed_limit_mg = 37;
        apply(&mut st, Key::CaffeineBedLimit, Act::Step(-1));
        assert_eq!(st.settings.caffeine.bed_limit_mg, 35);
        st.settings.caffeine.day_limit_mg = 5000;
        apply(&mut st, Key::CaffeineDayLimit, Act::Step(-1));
        assert_eq!(st.settings.caffeine.day_limit_mg, 1000);
        // What the rows set is what the add-on uses as it is.
        assert_eq!(st.settings.caffeine.sane(), st.settings.caffeine);
        // The reminder's switch.
        let remind = |st: &AppState| row(Section::Caffeine, st, Key::CaffeineRemind).map(|i| i.ctl);
        assert_eq!(remind(&st), Some(Ctl::Switch(Some(true))));
        apply(&mut st, Key::CaffeineRemind, Act::Toggle);
        assert!(!st.settings.caffeine.remind && st.cmds.iter().any(|c| matches!(c, Command::SaveSettings)));
        assert_eq!(remind(&st), Some(Ctl::Switch(Some(false))));
        apply(&mut st, Key::CaffeineRemind, Act::Toggle);
        assert!(st.settings.caffeine.remind);
    }

    #[test]
    fn the_sidebar_has_room_for_every_section_at_full_height() {
        // Every section but About is a row from the top, About sits 12 DIPs
        // above the card's bottom (`draw_sidebar`), with Prayer times,
        // Caffeine and AI usage all shown. The Mac's window buttons take
        // `TITLEBAR` (28) of its 600.
        let rows = (Section::ALL.len() - 1) as f32;
        let last = NAV_Y + rows * (NAV_H + NAV_GAP) - NAV_GAP;
        assert!(last + NAV_GAP <= 440.0 - 12.0 - NAV_H, "Windows: {last}");
        assert!(28.0 + last + NAV_GAP <= 600.0 - 12.0 - NAV_H, "Mac: {last}");
    }

    #[test]
    fn caffeine_fits_the_window_at_its_full_height_without_scrolling() {
        let st = with_caffeine();
        let content: f32 = blocks(Section::Caffeine, &st).iter().map(|b| block_h(&st, b) + GROUP_GAP).sum();
        assert!(content + 16.0 <= CARD_H - CONTENT_Y - 1.0, "{content}");
        // Its help lines say the half-life's usual range and the day's limits.
        let sub = |k| row(Section::Caffeine, &st, k).and_then(|i| i.sub).unwrap_or_default();
        assert_eq!(sub(Key::CaffeineHalfLife), "Most adults: 2 to 10 hours");
        assert_eq!(sub(Key::CaffeineDayLimit), "400 mg a day for healthy adults, 200 mg in pregnancy");
        assert_eq!(sub(Key::CaffeineRemind), format!("On the island, {} minutes before", caffeine::REMIND_BEFORE));
    }

    #[test]
    fn idle_looks_follow_the_theme() {
        let mut st = state();
        let looks = |st: &AppState| match row(Section::Appearance, st, Key::IdleLook).map(|i| i.ctl) {
            Some(Ctl::Choice(names, _)) => names,
            _ => Vec::new(),
        };
        assert!(!looks(&st).contains(&"Status"));
        st.settings.theme = Theme::Pill;
        assert!(looks(&st).contains(&"Status"));
        st.settings.theme = Theme::Oyen;
        assert!(looks(&st).contains(&"Oyen"));
        // Diorama rests as its picture: with the time, alone, or hidden. It
        // draws its clock for a status bar picked in Pill, and the picture
        // alone for eyes picked elsewhere.
        st.settings.theme = Theme::Diorama;
        st.settings.idle_style = IdleStyle::Status;
        assert_eq!(looks(&st), ["Clock", "Minimal", "Hidden"]);
        assert_eq!(row(Section::Appearance, &st, Key::IdleLook).map(|i| i.ctl), Some(Ctl::Choice(looks(&st), Some(0))));
        st.settings.idle_style = IdleStyle::Eyes;
        assert_eq!(row(Section::Appearance, &st, Key::IdleLook).map(|i| i.ctl), Some(Ctl::Choice(looks(&st), Some(1))));
        // A pick there is one of its three.
        apply(&mut st, Key::IdleLook, Act::Pick(2));
        assert_eq!(st.settings.idle_style, IdleStyle::Hidden);
        apply(&mut st, Key::IdleLook, Act::Pick(1));
        assert_eq!(st.settings.idle_style, IdleStyle::Minimal);
        st.cmds.clear();
        apply(&mut st, Key::IdleLook, Act::Pick(3));
        assert!(st.cmds.is_empty() && st.settings.idle_style == IdleStyle::Minimal);
    }

    /// Where a theme comes in the pickers. No `_` arm: a theme added to the
    /// enum stops this compiling until it has a place, and then the test
    /// below asks for its card.
    fn place(t: Theme) -> usize {
        match t {
            Theme::Classic => 0,
            Theme::Oyen => 1,
            Theme::Glass => 2,
            Theme::Pill => 3,
            Theme::Diorama => 4,
            Theme::Minimal => 5,
            Theme::Sakura => 6,
            Theme::Noel => 7,
            Theme::Kuromi => 8,
            Theme::Honey => 9,
        }
    }

    #[test]
    fn every_theme_has_a_card_in_the_pickers_order() {
        assert_eq!(THEMES.map(|t| t.1), ["Classic", "Oyen", "Glass", "Pill", "Diorama", "Minimal", "Sakura", "Noel", "Kuromi", "Honey"]);
        for (i, (theme, name, line)) in THEMES.iter().enumerate() {
            assert_eq!(place(*theme), i, "{name}");
            assert!(!line.is_empty(), "{name} says what it is");
        }
    }

    #[test]
    fn the_theme_cards_sit_three_to_a_row_as_wide_as_the_content() {
        // The content column: the card less the sidebar and the padding.
        let r = Rect::new(SIDEBAR_W + PAD, CONTENT_Y, CARD_W - SIDEBAR_W - 2.0 * PAD, block_h(&state(), &Block::Themes));
        let cards: Vec<Rect> = (0..THEMES.len()).map(|i| theme_card(r, i)).collect();
        for row in cards.chunks(THEME_COLS) {
            assert!(row.iter().all(|c| c.y == row[0].y));
        }
        assert_eq!(r.h, GROUP_TITLE_H + 4.0 * THEME_CARD_H + 3.0 * THEME_GAP);
        for (i, c) in cards.iter().enumerate() {
            assert_eq!((c.w, c.h), (180.0, THEME_CARD_H), "card {i}");
            assert!(c.x >= r.x && c.right() <= r.right() && c.y >= r.y + GROUP_TITLE_H && c.bottom() <= r.bottom(), "card {i} leaves the block: {c:?}");
            for (j, d) in cards[..i].iter().enumerate() {
                let apart = c.x >= d.right() + THEME_GAP || d.x >= c.right() + THEME_GAP || c.y >= d.bottom() + THEME_GAP || d.y >= c.bottom() + THEME_GAP;
                assert!(apart, "cards {j} and {i} touch");
            }
        }
        // A row ends where the groups under the cards do, and the second
        // starts under the first.
        assert_eq!((cards[0].x, cards[2].right(), cards[3].x), (r.x, r.right(), r.x));
        // Every card's line keeps its measure, and its little screen has
        // room for the widest island drawn on it with air either side.
        assert!(cards[0].w - 24.0 >= THEME_LINE_W);
        assert!(cards[0].w - 20.0 >= DIORAMA_CARD_W + 2.0 * 16.0);
    }

    #[test]
    fn appearance_fits_the_window_at_its_full_height_without_scrolling() {
        let mut st = state();
        // In every theme: Pill's fifth idle look is one more choice in its
        // row, not one more row.
        for (theme, _, _) in THEMES {
            st.settings.theme = theme;
            let content: f32 = blocks(Section::Appearance, &st).iter().map(|b| block_h(&st, b) + GROUP_GAP).sum();
            // What the card shows under its title, less the room the scroll
            // keeps under the last block.
            assert!(content + 16.0 <= CARD_H - CONTENT_Y - 1.0, "{theme:?}: {content}");
        }
    }

    #[test]
    fn the_diorama_card_shows_the_themes_picture_whole_at_its_own_size() {
        let screen = Rect::new(282.0, 104.0, 160.0, THEME_PREVIEW_H);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            let p = diorama_picture(scale);
            // The card's pane, 120 x 38 DIP, to the pixel.
            assert_eq!(p.w as f32, DIORAMA_CARD_W * scale, "{scale}");
            assert!((p.h as f32 - studio_diorama::H * scale).abs() <= 0.5, "{scale}: {} px tall", p.h);
            assert_eq!(p.bgra.len(), (p.w * p.h * 4) as usize, "{scale}");
            // Its place has the picture's own shape (so nothing of it is
            // cropped or stretched) on whole pixels, inside the screen.
            let at = diorama_spot(screen, (p.w, p.h), scale);
            assert_eq!(((at.w * scale).round(), (at.h * scale).round()), (p.w as f32, p.h as f32), "{scale}: {at:?}");
            assert!((at.w / at.h - p.w as f32 / p.h as f32).abs() < 1e-4, "{scale}: {at:?}");
            for v in [at.x, at.y] {
                assert!((v * scale - (v * scale).round()).abs() < 1e-3, "{scale}: {at:?}");
            }
            assert!((at.center().x - screen.center().x).abs() <= 0.5 / scale + 1e-3, "{scale}: {at:?}");
            assert!((at.y - (screen.y + DIORAMA_FLOAT)).abs() <= 0.5 / scale + 1e-3 && at.bottom() + 2.0 < screen.bottom(), "{scale}: {at:?}");
            // Room beside it on the card's screen, as beside Pill's capsule.
            assert!(at.x - screen.x >= 16.0 && screen.right() - at.right() >= 16.0, "{scale}: {at:?}");
        }
        // A morning: the sun is up and the glass ball rests on the house.
        assert!(!DIORAMA_MOMENT.night() && DIORAMA_MOMENT.lens == DIORAMA_MOMENT.rest_lens());
        assert_eq!(DIORAMA_MOMENT.clock.map(|c| (c.hour, c.minute)), Some((10, 8)));
        assert_eq!(DIORAMA_MOMENT.minute, 10.0 * 60.0 + 8.0);
    }

    #[test]
    fn the_diorama_cards_picture_is_painted_once_and_goes_with_the_window() {
        let view = View::new(Section::Appearance);
        let (first, replaced) = diorama_image(2.0);
        assert!(replaced.is_none());
        assert_eq!((first.width, first.height), (240, 76));
        // Drawn again, it is the same painting.
        let (again, replaced) = diorama_image(2.0);
        assert!(std::sync::Arc::ptr_eq(&first, &again) && replaced.is_none());
        // On a screen of another scale it is painted for that one, and the
        // canvas gets the old painting to let go of.
        let (small, replaced) = diorama_image(1.0);
        assert_eq!((small.width, small.height), (120, 38));
        assert!(replaced.is_some_and(|old| std::sync::Arc::ptr_eq(&old, &first)));
        // The window closes: nothing of it is kept.
        drop(view);
        assert!(DIORAMA_KEPT.with(|kept| kept.borrow().is_none()));
    }

    #[test]
    fn motion_glides_without_overshoot_and_stops() {
        let mut m = Motion::default();
        // Asked for the first time, a value starts where it's going: the
        // window opens complete.
        m.begin(1.0, false);
        assert_eq!(m.slide(7, 100.0, SLIDE), 100.0);
        assert!(!m.moving);
        // Sent elsewhere, it moves a little every frame at 144 Hz, never
        // past where it's going, and stops there.
        let (mut t, mut last, mut frames) = (1.0, 100.0f32, 0);
        loop {
            t += 1.0 / 144.0;
            m.begin(t, false);
            let x = m.slide(7, 0.0, SLIDE);
            assert!(x <= last + 1e-4 && x >= 0.0, "frame {frames}: {x} after {last}");
            last = x;
            frames += 1;
            if !m.moving {
                break;
            }
            assert!(frames < 144, "still moving after a second");
        }
        assert_eq!(last, 0.0);
        // About a third of a second, then no more frames.
        assert!((30..60).contains(&frames), "{frames} frames");
        m.begin(t + 1.0 / 144.0, false);
        assert_eq!(m.slide(7, 0.0, SLIDE), 0.0);
        assert!(!m.moving);
        // A switch's knob arrives sooner; a hover wash sooner still.
        let count = |pace: f32| {
            let mut m = Motion::default();
            m.begin(1.0, false);
            m.fade(1, 0.0, pace);
            let (mut t, mut n) = (1.0, 0);
            loop {
                t += 1.0 / 144.0;
                m.begin(t, false);
                m.fade(1, 1.0, pace);
                n += 1;
                if !m.moving || n > 300 {
                    return n;
                }
            }
        };
        assert!(count(WASH) < count(SWITCHING) && count(SWITCHING) <= 48, "wash {} switch {}", count(WASH), count(SWITCHING));
        // Less motion (or a picture): everything lands at once.
        m.begin(t + 1.0, true);
        assert_eq!(m.slide(7, 50.0, SLIDE), 50.0);
        assert!(!m.moving);
        // Out of rest, the first step is about one refresh, however long the
        // window was still: no jump as it starts.
        let mut m = Motion::default();
        m.begin(1.0, false);
        m.slide(9, 0.0, SLIDE);
        m.begin(10.0, false);
        let first = m.slide(9, 100.0, SLIDE);
        assert!(first > 0.0 && first < 3.0, "first step {first}");
        // A long pause on the way doesn't jump either: a step is at most a 30th of a second.
        m.begin(20.0, false);
        let next = m.slide(9, 100.0, SLIDE);
        assert!(next < 40.0, "{first} then {next}");
        // Another section opens: the switch in a row's place starts as it is
        // (no slide from the last section's), while the sidebar's highlight
        // glides on.
        let mut m = Motion::default();
        m.begin(1.0, false);
        m.slide(1, 0.0, SLIDE);
        m.content = true;
        m.fade(2, 1.0, SWITCHING);
        m.begin(1.0 + 1.0 / 144.0, false);
        m.leave_section();
        let highlight = m.slide(1, 100.0, SLIDE);
        m.content = true;
        assert_eq!(m.fade(2, 0.0, SWITCHING), 0.0);
        assert!(highlight > 0.0 && highlight < 100.0 && m.moving, "{highlight}");
    }

    #[test]
    fn lyrics_timing_reads_as_earlier_or_later() {
        assert_eq!(offset_text(0), "On time");
        assert_eq!(offset_text(300), "−0.3 s");
        assert_eq!(offset_text(-1200), "+1.2 s");
    }
}
