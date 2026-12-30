//! User settings, stored as JSON next to the data store.

use crate::ielts::Spice;
use crate::pomodoro::PomodoroConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleStyle {
    /// Small pill with a clock and battery ring.
    Clock,
    /// Small blank pill (like a MacBook notch).
    Minimal,
    /// A friendly pair of blinking eyes.
    Eyes,
    /// Nothing visible until the cursor reaches the top edge.
    Hidden,
    /// A wider pill like a status bar: the date and time, the volume and
    /// the battery (the Pill theme; the other themes show the clock).
    Status,
}

/// How the island looks. Pages and live activities work the same in every theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// The plain black island.
    #[default]
    Classic,
    /// Oyen, the Oyenza cat, lives in the island: he peeks over its edge
    /// while it rests, bobs to the music and takes Oyen's orange as accent.
    Oyen,
    /// Liquid glass: the island bends, frosts and tints what's under it.
    Glass,
    /// Pill: the island floats a little below the top edge as a black
    /// capsule, with its own layouts: the time and battery at rest, the song
    /// while music plays, a rounded card when it opens.
    Pill,
    /// Diorama: the Pill theme's floating island, and at rest a small
    /// window onto a pixel-art place that keeps the day's hours: a house, a
    /// tree, the sun and the moon on their way across, and a glass ball
    /// that rolls from the house to the tree when night falls
    /// (`crates/studio-diorama`). Everything else is Pill's.
    Diorama,
    /// Minimal (fork): a soft graphite island, thin edge, quiet grey accent.
    Minimal,
    /// Sakura (fork): a rosewood island with falling cherry blossoms.
    Sakura,
    /// A winter night with falling snow and a snow-capped dock.
    Noel,
    /// Violet nights, a skull bow and falling hearts.
    Kuromi,
    /// A bee costume and golden honeycomb on black.
    Honey,
}

/// How sure the app must be that a full-screen window is a game (fork).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameDetect {
    /// Direct3D exclusive full screen, or a game library's folder.
    Strict,
    /// Strict, plus what Windows itself has recognised as a game.
    #[default]
    Normal,
    /// Any full-screen app except browsers, video players and chat.
    Any,
}

/// A light that runs round the island's edge (fork).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowStyle {
    #[default]
    Off,
    /// The colour, breathing slowly.
    Soft,
    /// The colour, steady.
    Steady,
    /// One short comet circling the edge.
    Chase,
    /// Two comets, opposite each other.
    Orbit,
    /// Colours drifting round the whole edge.
    Rainbow,
    /// Moving lights behind the island.
    Aura,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuraColor {
    #[default]
    Theme,
    Neon,
    Sunset,
    Lagoon,
    Custom,
}

/// How thick the edge light's line is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowWidth {
    Thin,
    #[default]
    Normal,
    Bold,
}

impl GlowWidth {
    pub fn px(self) -> f32 {
        match self {
            GlowWidth::Thin => 1.0,
            GlowWidth::Normal => 1.6,
            GlowWidth::Bold => 2.6,
        }
    }
}

/// How fast the moving kinds of edge light go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl GlowSpeed {
    pub fn factor(self) -> f64 {
        match self {
            GlowSpeed::Slow => 0.5,
            GlowSpeed::Normal => 1.0,
            GlowSpeed::Fast => 1.8,
        }
    }
}

/// The edge light's colour: the theme's own, or a preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlowColor {
    #[default]
    Theme,
    Pink,
    Lavender,
    Ice,
    Mint,
    Gold,
}

impl GlowColor {
    pub const ALL: [GlowColor; 6] = [GlowColor::Theme, GlowColor::Pink, GlowColor::Lavender, GlowColor::Ice, GlowColor::Mint, GlowColor::Gold];

    pub fn name(self) -> &'static str {
        match self {
            GlowColor::Theme => "Theme",
            GlowColor::Pink => "Pink",
            GlowColor::Lavender => "Lavender",
            GlowColor::Ice => "Ice",
            GlowColor::Mint => "Mint",
            GlowColor::Gold => "Gold",
        }
    }

    /// `None`: the theme's accent.
    pub fn rgb(self) -> Option<u32> {
        match self {
            GlowColor::Theme => None,
            GlowColor::Pink => Some(0xF4A7BC),
            GlowColor::Lavender => Some(0xB9A6F2),
            GlowColor::Ice => Some(0x9FD3F5),
            GlowColor::Mint => Some(0x9BE3C4),
            GlowColor::Gold => Some(0xF2CF7A),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorChoice {
    Primary,
    /// The monitor under the cursor when Poni starts.
    Cursor,
}

/// Bumped when defaults change in a way existing files should pick up.
pub const SETTINGS_VERSION: u32 = 8;

fn version_zero() -> u32 {
    0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockEdge {
    Auto,
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockApps {
    #[default]
    All,
    Pinned,
    Running,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockMonitors { #[default] All, Primary, Island }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockHide {
    Never,
    #[default]
    #[serde(alias = "always")]
    Maximized,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockTray { None, #[default] Primary, All }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockQuick { Off, #[default] Auto, Always }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockBattery { #[default] Control, Today, Windows }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockStartLogo { #[default] Accent, White, Windows }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockSpeed { Slow, #[default] Normal, Fast }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockAlign { Start, #[default] Centre }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartIcon {
    Folder, Music, Gamepad, Camera, Bolt, Gear,
    #[default]
    #[serde(other)]
    Apps,
}

/// A visual grouping of existing pins. Never used as a source of launch targets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartSlot {
    pub folder: Option<String>,
    #[serde(default)]
    pub icon: StartIcon,
    pub paths: Vec<String>,
}

/// The dock has its own settings, independent of the island's display and size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockOptions {
    pub edge: DockEdge,
    pub monitors: DockMonitors,
    pub hide: DockHide,
    pub monitor_apps: bool,
    pub apps: DockApps,
    pub floating: bool,
    pub full_width: bool,
    pub zoom: bool,
    pub speed: DockSpeed,
    pub vertical_align: DockAlign,
    pub hide_fullscreen: bool,
    pub replace_windows: bool,
    pub tray: DockTray,
    pub tray_pins: Vec<String>,
    pub height: u32,
    pub tray_order: Vec<String>,
    pub status_order: Vec<String>,
    pub badges: bool,
    pub desktop: bool,
    pub desktop_line: bool,
    pub mic: bool,
    pub network: bool,
    pub net_speed: bool,
    pub quick: DockQuick,
    pub battery: DockBattery,
    pub language: bool,
    pub start_cat: bool,
    pub start_logo: DockStartLogo,
    pub wheel_volume: bool,
    pub icon_scale: u32,
    pub opacity: u32,
    pub glass_blur: bool,
    pub follow_theme: bool,
    pub reserve_space: bool,
    pub previews: bool,
    pub number_keys: bool,
    pub win_v: bool,
    pub alt_tab: bool,
    pub start: bool,
    pub search: bool,
    pub sound: bool,
    pub clock: bool,
    pub size: u32,
    pub gap: u32,
    pub pins: Option<Vec<String>>,
    pub windows_pins: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed_recommendations: Vec<String>,
    /// Local changes to the Start layout exported by Windows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added_start_pins: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub start_slots: Vec<StartSlot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_start_pins: Vec<String>,
    pub sync_windows_pins: bool,
}

impl Default for DockOptions {
    fn default() -> Self {
        Self {
            edge: DockEdge::Bottom, monitors: DockMonitors::All, hide: DockHide::Maximized, monitor_apps: false, apps: DockApps::All, floating: true,
            full_width: false, zoom: true, speed: DockSpeed::Normal, vertical_align: DockAlign::Centre, hide_fullscreen: true, replace_windows: false, tray: DockTray::Primary, tray_pins: Vec::new(), height: 0, tray_order: Vec::new(), status_order: Vec::new(),
            badges: true, desktop: false, desktop_line: true, mic: true,
            network: true, net_speed: false, quick: DockQuick::Auto, battery: DockBattery::Control,
            language: true, start_cat: true, start_logo: DockStartLogo::Accent, wheel_volume: false,
            icon_scale: 100, opacity: 86, glass_blur: true, follow_theme: true, reserve_space: false, previews: true, number_keys: true, win_v: true, alt_tab: true,
            start: true, search: true, sound: true, clock: false,
            size: 48, gap: 8, pins: None, windows_pins: None, removed_recommendations: Vec::new(),
            added_start_pins: Vec::new(), hidden_start_pins: Vec::new(), sync_windows_pins: true,
            start_slots: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Missing in files written before versioning (treated as 0).
    #[serde(default = "version_zero")]
    pub settings_version: u32,
    pub theme: Theme,
    pub app_font: String,
    pub idle_style: IdleStyle,
    /// The edge light (fork); files from before it have none.
    #[serde(default)]
    pub glow: GlowStyle,
    #[serde(default)]
    pub glow_color: GlowColor,
    pub aura_color: AuraColor,
    pub aura_rgb: [u8; 3],
    #[serde(default)]
    pub game_detect: GameDetect,
    /// The dock of pinned apps at the bottom of the screen (fork, beta).
    #[serde(default)]
    pub dock: bool,
    pub dock_options: DockOptions,
    #[serde(default)]
    pub glow_width: GlowWidth,
    #[serde(default)]
    pub glow_speed: GlowSpeed,
    pub use_24h: bool,
    /// Delay before hover expands the island.
    pub hover_delay_ms: u32,
    /// Grace period after the cursor leaves before collapsing (0 = the
    /// island starts closing on the next frame).
    pub collapse_delay_ms: u32,
    /// Width of the expanded island in DIPs (bigger = roomier pages).
    pub expanded_width: f32,
    pub hide_in_fullscreen: bool,
    /// Step aside over maximized windows: the resting island turned into the
    /// Hidden look's invisible strip while an app window reached the top of
    /// the screen under it. 0.2.4 and 0.2.5 did it by default and it read as
    /// the island vanishing, so it's gone from the menu and Settings and
    /// always off (`sanitized`); the Hidden idle look is the way to keep the
    /// top edge clear. The key stays so files from those versions still load.
    pub step_aside: bool,
    pub monitor: MonitorChoice,
    /// Where the island sits along the top edge once dragged there: its
    /// centre as a share of the monitor's width (0 the left edge, 1 the
    /// right), kept on screen ([`crate::spot`]). None: the middle.
    pub island_x: Option<f32>,
    pub show_media_activity: bool,
    pub lyrics: bool,
    /// Romanized "pronunciation" line under Japanese, Korean and Chinese lyrics.
    pub lyrics_pronunciation: bool,
    /// Shift synced lyrics: positive shows each line earlier (ms).
    pub lyrics_offset_ms: i32,
    pub hud_volume: bool,
    pub hud_power: bool,
    pub hud_bluetooth: bool,
    pub sounds: bool,
    /// Page shown first when expanding ("media", "today", "health", "shelf", "tasks", "focus", "ai", "oyenza").
    pub start_page: String,
    /// Remember the last page instead of `start_page`.
    pub remember_page: bool,
    /// Tabs taken off the header's row in Settings, by page key: Music,
    /// Today, Shelf, Tasks and Focus can go, and Notifications, which is off
    /// while its key is here. Keys this version doesn't know are kept, so a
    /// newer Studio's choices survive a save.
    pub hidden_tabs: Vec<String>,
    /// Header order by stable page keys, including temporarily hidden tabs.
    pub tab_order: Vec<String>,
    pub pomodoro: PomodoroConfig,
    /// Oyenza (once signed in): show sums and senders on the island straight
    /// away. Off: they wait for a click on Show, so a shared screen shows none.
    pub oyenza_show_amounts: bool,
    /// Keep the System page's charts going while it's closed (a light reading
    /// of the kernel counters once a second), so they're full when it opens.
    /// Only while the System tab is on ([`Settings::system_history_on`]).
    pub system_history: bool,
    pub check_updates: bool,
    pub download_updates: bool,
    /// Add-ons switched on, by id (`poni_core::addons`). Ids this version
    /// doesn't know are kept, so a newer Poni's choices survive a save.
    pub addons: BTreeMap<String, bool>,
    /// The Prayer times add-on's choices.
    pub prayer: PrayerSettings,
    /// The Caffeine add-on's choices: bedtime, half-life, the limits, the reminder.
    pub caffeine: crate::caffeine::Prefs,
    /// Show over games: while a full-screen app is in front, the island
    /// shows its frame rate, the GPU's load and temperature and the CPU's
    /// load. Turning it on also keeps the island on top of full-screen apps.
    pub game_stats: bool,
    pub game_fps: bool,
    pub game_gpu: bool,
    pub game_temp: bool,
    pub game_cpu: bool,
    pub game_cpu_temp: bool,
    pub game_ram: bool,
    /// The AI tab's choices (its readers are the `studio-usage` crate).
    pub usage: UsageSettings,
    /// The Record page's choices (Oyenza Studio Recorder).
    pub record: RecordSettings,
    /// Notifications' choices: which apps the island shows, and
    /// whether who it's from and the message show at once.
    pub notifications: crate::notifications::NotificationSettings,
    /// How Oyen talks on the IELTS page (Sopan, Gaul or Ngegas, the default).
    pub ielts_spice: Spice,
    /// Meeting notes' live words (Studio Pro): the meeting's sound also goes
    /// to Soniox while it is recorded, and the words show as people talk.
    /// Off until the person turns it on (`poni_core::notes_live`).
    pub notes_live: bool,
}

/// What the AI tab shows and whether it gives heads-up notices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageSettings {
    /// Services the person hid, by key (`studio_usage::ProviderId::key`). Keys this
    /// version doesn't know are kept, so a newer Studio's choices survive a save.
    pub hidden: Vec<String>,
    /// Services shown even when nothing of them is on this computer (the
    /// ones that take a typed key), by key.
    pub added: Vec<String>,
    /// Heads-up notices: a limit getting close, running out or coming back.
    /// Off (the default), the tab reads only while it is open.
    pub notices: bool,
    /// The notice for a limit getting close comes once this much of it is used (percent).
    pub near_pct: u8,
}

impl Default for UsageSettings {
    fn default() -> Self {
        Self { hidden: Vec::new(), added: Vec::new(), notices: false, near_pct: 80 }
    }
}

/// What the Record page records next: its last picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordSettings {
    pub target: crate::recorder::Target,
    pub camera: bool,
    pub microphone: bool,
    pub system_audio: bool,
}

impl Default for RecordSettings {
    fn default() -> Self {
        Self { target: crate::recorder::Target::Screen, camera: false, microphone: true, system_audio: false }
    }
}

impl RecordSettings {
    pub fn inputs(&self) -> crate::recorder::Inputs {
        crate::recorder::Inputs { camera: self.camera, microphone: self.microphone, system_audio: self.system_audio }
    }
}

/// What plays when a prayer's time comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrayerSound {
    /// The adzan recording (Subuh plays the tone: the recording isn't Subuh's adzan).
    Adzan,
    /// A short system tone.
    #[default]
    Tone,
    Silent,
}

/// Whose prayer times and Hijri dates the add-on follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrayerFollow {
    /// Kemenag RI: its times, and the government's Hijri calendar (MABIMS, isbat).
    #[default]
    Kemenag,
    /// Muhammadiyah: Majelis Tarjih's times (Subuh at 18°) for Indonesian
    /// places, and the Kalender Hijriah Global Tunggal (KHGT) everywhere.
    Muhammadiyah,
}

impl PrayerFollow {
    pub fn calendar(self) -> crate::hijri::Calendar {
        match self {
            PrayerFollow::Kemenag => crate::hijri::Calendar::Kemenag,
            PrayerFollow::Muhammadiyah => crate::hijri::Calendar::Khgt,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrayerSettings {
    /// The place the times are for: its id in the add-on's place list, or
    /// "w:lat,lng" for a city abroad. None until one is found or picked.
    pub place: Option<String>,
    /// That city abroad as its own few lines (`prayer::World::excerpt`): its
    /// name, country, point and clock, so its times need nothing online.
    pub world_place: Option<String>,
    /// Let Windows' location pick the nearest place, and pick again when the
    /// PC moves. Picking a place by hand turns this off.
    pub follow_location: bool,
    pub sound: PrayerSound,
    /// Minutes before each prayer the island counts down (0 = no countdown).
    pub remind_before_min: u32,
    /// Pause music that is playing when the adzan starts (it stays paused).
    pub pause_music: bool,
    /// Kemenag's times and calendar, or Muhammadiyah's.
    pub follow: PrayerFollow,
}

impl Default for PrayerSettings {
    fn default() -> Self {
        Self {
            place: None,
            world_place: None,
            follow_location: true,
            sound: PrayerSound::Tone,
            remind_before_min: 10,
            pause_music: true,
            follow: PrayerFollow::Kemenag,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            theme: Theme::Classic,
            app_font: "Outfit".into(),
            idle_style: IdleStyle::Clock,
            glow: GlowStyle::Off,
            glow_color: GlowColor::Theme,
            aura_color: AuraColor::Theme,
            aura_rgb: [195, 152, 255],
            game_detect: GameDetect::Normal,
            dock: false,
            dock_options: DockOptions::default(),
            glow_width: GlowWidth::Normal,
            glow_speed: GlowSpeed::Normal,
            use_24h: true,
            hover_delay_ms: 220,
            collapse_delay_ms: 0,
            expanded_width: 620.0,
            hide_in_fullscreen: false,
            step_aside: false,
            monitor: MonitorChoice::Primary,
            island_x: None,
            show_media_activity: true,
            lyrics: true,
            lyrics_pronunciation: true,
            lyrics_offset_ms: 0,
            hud_volume: true,
            hud_power: true,
            hud_bluetooth: true,
            sounds: true,
            start_page: "media".into(),
            remember_page: true,
            hidden_tabs: vec!["system".into()],
            tab_order: Vec::new(),
            pomodoro: PomodoroConfig::default(),
            oyenza_show_amounts: false,
            system_history: true,
            check_updates: true,
            download_updates: false,
            addons: BTreeMap::new(),
            prayer: PrayerSettings::default(),
            caffeine: crate::caffeine::Prefs::default(),
            game_stats: true,
            game_fps: true, game_gpu: true, game_temp: true, game_cpu: true, game_cpu_temp: false, game_ram: false,
            usage: UsageSettings::default(),
            record: RecordSettings::default(),
            notifications: crate::notifications::NotificationSettings::default(),
            ielts_spice: Spice::default(),
            notes_live: false,
        }
    }
}

impl Settings {
    /// Show over games needs the island on top of full-screen apps, so the
    /// two follow each other: turning the readout on picks Stay on top, and
    /// picking Hide afterwards turns the readout off. `before` is the state
    /// the change started from.
    pub fn pair_game_stats(&mut self, before: &Settings) {
        if !(self.game_stats && self.hide_in_fullscreen) {
            return;
        }
        if before.game_stats && !before.hide_in_fullscreen {
            self.game_stats = false;
        } else {
            self.hide_in_fullscreen = false;
        }
    }

    /// Is the add-on `id` switched on? One taken down for now
    /// (`addons::TAKEN_DOWN`) never is, whatever the file says; the file
    /// keeps the choice.
    pub fn addon_on(&self, id: &str) -> bool {
        !crate::addons::taken_down(id) && self.addons.get(id).copied().unwrap_or(false)
    }

    pub fn set_addon(&mut self, id: &str, on: bool) {
        self.addons.insert(id.to_string(), on);
    }

    /// The System add-on is on: the System tab shows.
    pub fn system_on(&self) -> bool {
        !self.hidden_tabs.iter().any(|tab| tab == "system")
    }

    /// The System page's readings go on while it's closed: its history
    /// switch, and only while System itself is on.
    pub fn system_history_on(&self) -> bool {
        self.system_on() && self.system_history
    }

    /// Has the person never switched the add-on `id` on or off? An add-on
    /// that switches itself on when first needed (Japanese readings) does so
    /// only then: one switched off by hand stays off.
    pub fn addon_unset(&self, id: &str) -> bool {
        !self.addons.contains_key(id)
    }

    /// Screen recorder: on once Oyenza Studio Recorder is `installed`, unless
    /// the person switched it off (installing the recorder is the switch).
    pub fn recorder_on(&self, installed: bool) -> bool {
        installed && self.addons.get(crate::addons::SCREEN_RECORDER.id).copied().unwrap_or(true)
    }

    /// AI usage is on for an account with Studio Pro (`pro`): the AI tab shows
    /// and its readers may run. It comes on with Pro, until switched off.
    pub fn ai_usage_on(&self, pro: bool) -> bool {
        pro && self.addons.get(crate::addons::AI_USAGE.id).copied().unwrap_or(true)
    }

    /// Clamp values a user may have hand-edited into nonsense.
    pub fn sanitized(mut self) -> Self {
        // Only untouched old defaults move.
        // v2: hover opens after a 220 ms dwell (140 ms caught pointers on
        // their way to browser tabs).
        if self.settings_version < 2 && self.hover_delay_ms == 140 {
            self.hover_delay_ms = 220;
        }
        // v3: the island closes as soon as the pointer leaves it (the old
        // 380 ms grace read as lag; coming back while it closes reopens it).
        if self.settings_version < 3 && self.collapse_delay_ms == 380 {
            self.collapse_delay_ms = 0;
        }
        // v4: Clipboard history became an add-on, off by default (it left the
        // app after 0.2.8, and its old `clipboard_history` key is dropped on
        // the next save). A Clipboard start page opens Music.
        if self.settings_version < 4 && self.start_page == "clipboard" {
            self.start_page = "media".into();
        }
        // v5: Notifications left the add-ons (it's on wherever Windows lets the
        // copy read notifications, and its chip in Settings' tabs row switches
        // it off). One switched off by hand as an add-on stays off, as a hidden
        // tab. Its old key stays in the file, unread, as keys this version
        // doesn't know do.
        if self.settings_version < 5 && self.addons.get("notifications") == Some(&false) && !self.hidden_tabs.iter().any(|k| k == "notifications") {
            self.hidden_tabs.push("notifications".into());
        }
        // v6: the fork's common idle layout and automatic game readout.
        // Preserve Hidden and previously chosen non-default fullscreen modes;
        // migrate the old default (hide fullscreen, readout off) once.
        if self.settings_version < 6 {
            if self.idle_style != IdleStyle::Hidden { self.idle_style = IdleStyle::Clock; }
            if !self.game_stats && self.hide_in_fullscreen {
                self.game_stats = true;
                self.hide_in_fullscreen = false;
            }
            if self.game_detect == GameDetect::Strict { self.game_detect = GameDetect::Normal; }
        }
        if self.settings_version < 7 {
            // Older files did not distinguish an automatic off from a manual
            // off. Enable the old default-off senders once on upgrade.
            for sender in &mut self.notifications.apps {
                if !crate::notifications::previously_enabled(&sender.id, &sender.name) {
                    sender.on = true;
                }
            }
        }
        // System used to be opt-in under Add-ons. After migration the Tabs
        // switch is authoritative, even when an old add-on key is still set.
        if self.settings_version < 8 {
            self.hidden_tabs.retain(|tab| tab != "system" && tab != "addons");
            if !self.addon_on("system") {
                self.hidden_tabs.push("system".into());
            }
        }
        self.settings_version = self.settings_version.max(SETTINGS_VERSION);
        self.dock_options.size = self.dock_options.size.clamp(32, 72);
        self.dock_options.gap = self.dock_options.gap.min(24);
        self.dock_options.icon_scale = self.dock_options.icon_scale.clamp(100, 150);
        self.dock_options.opacity = self.dock_options.opacity.clamp(30, 100);
        self.hidden_tabs.retain(|tab| tab != "discord");
        // Step aside is no longer offered: the island stays over maximized windows.
        self.step_aside = false;
        // Show over games needs the island on top of full-screen apps.
        if self.game_stats {
            self.hide_in_fullscreen = false;
        }
        self.hover_delay_ms = self.hover_delay_ms.min(2000);
        self.lyrics_offset_ms = self.lyrics_offset_ms.clamp(-5000, 5000);
        self.collapse_delay_ms = self.collapse_delay_ms.min(5000);
        if !self.expanded_width.is_finite() {
            self.expanded_width = 620.0;
        }
        self.expanded_width = self.expanded_width.clamp(480.0, 900.0);
        self.island_x = self.island_x.filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 1.0));
        let p = &mut self.pomodoro;
        p.focus_min = p.focus_min.clamp(1, 180);
        p.short_break_min = p.short_break_min.clamp(1, 60);
        p.long_break_min = p.long_break_min.clamp(1, 120);
        p.long_every = p.long_every.min(12);
        self.prayer.remind_before_min = self.prayer.remind_before_min.min(60);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_pins_are_optional_and_independent_of_the_taskbar() {
        let mut dock: DockOptions = serde_json::from_str("{}").unwrap();
        assert!(dock.added_start_pins.is_empty());
        assert!(dock.hidden_start_pins.is_empty());
        assert!(!serde_json::to_string(&dock).unwrap().contains("_start_pins"));
        dock.added_start_pins.push("New.lnk".into());
        dock.hidden_start_pins.push("App.lnk".into());
        let saved = serde_json::to_string(&dock).unwrap();
        let loaded: DockOptions = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.added_start_pins, ["New.lnk"]);
        assert_eq!(loaded.hidden_start_pins, ["App.lnk"]);
        assert_eq!(loaded.pins, None);
        assert!(loaded.removed_recommendations.is_empty());
    }

    #[test]
    fn dock_auto_hide_respects_desktop_in_old_profiles() {
        let old: DockOptions = serde_json::from_str(r#"{"hide":"always"}"#).unwrap();
        assert_eq!(old.hide, DockHide::Maximized);
        let off: DockOptions = serde_json::from_str(r#"{"hide":"never"}"#).unwrap();
        assert_eq!(off.hide, DockHide::Never);
    }

    #[test]
    fn old_dock_switch_loads_new_defaults_and_clamps_user_sizes() {
        let old: Settings = serde_json::from_str(r#"{"dock":true,"hidden_tabs":["discord","media"]}"#).unwrap();
        let mut settings = old.sanitized();
        assert!(settings.dock);
        assert!(settings.game_stats && !settings.hide_in_fullscreen);
        assert!(!settings.dock_options.replace_windows);
        assert_eq!(settings.hidden_tabs, vec!["media", "system"]);
        settings.dock_options.size = 1000;
        settings.dock_options.gap = 100;
        settings.dock_options.icon_scale = 0;
        let settings = settings.sanitized();
        assert_eq!((settings.dock_options.size, settings.dock_options.gap, settings.dock_options.icon_scale), (72, 24, 100));
    }

    #[test]
    fn partial_json_fills_defaults() {
        // An old file's "water" block (the page Health replaced) is ignored.
        let s: Settings = serde_json::from_str(r#"{"idle_style":"eyes","water":{"goal_ml":1500}}"#).unwrap();
        assert_eq!(s.idle_style, IdleStyle::Eyes);
        assert_eq!(s.pomodoro.focus_min, 25);
    }

    #[test]
    fn addons_are_off_until_switched_on_and_unknown_ones_survive() {
        let mut s = Settings::default();
        assert!(!s.addon_on("sholat"));
        s.set_addon("sholat", true);
        assert!(s.addon_on("sholat"));
        // A newer Poni's add-on stays in the file when this one saves it.
        let s: Settings = serde_json::from_str(r#"{"addons":{"sholat":true,"future":true}}"#).unwrap();
        assert!(s.addon_on("sholat"));
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(back.addon_on("future"));
        // Files from before add-ons have none on.
        let old: Settings = serde_json::from_str(r#"{"settings_version":3}"#).unwrap();
        assert!(old.addons.is_empty());
    }

    #[test]
    fn an_addon_switched_off_by_hand_is_no_longer_unset() {
        let mut s = Settings::default();
        assert!(s.addon_unset("ja"));
        s.set_addon("ja", true);
        assert!(!s.addon_unset("ja"));
        s.set_addon("ja", false);
        assert!(!s.addon_unset("ja"), "off by hand: the person's word, kept");
        assert!(!s.addon_on("ja"));
        // It survives a save and a load.
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(!back.addon_unset("ja"));
    }

    #[test]
    fn prayer_defaults_follow_location_with_a_tone_ten_minutes_before() {
        let p = Settings::default().prayer;
        assert_eq!((p.place, p.follow_location, p.sound, p.remind_before_min, p.pause_music), (None, true, PrayerSound::Tone, 10, true));
        let s: Settings = serde_json::from_str(r#"{"prayer":{"place":"jakarta","sound":"adzan","remind_before_min":600}}"#).unwrap();
        let s = s.sanitized();
        assert_eq!((s.prayer.place.as_deref(), s.prayer.sound, s.prayer.remind_before_min), (Some("jakarta"), PrayerSound::Adzan, 60));
        assert!(s.prayer.follow_location);
        assert_eq!(s.prayer.follow, PrayerFollow::Kemenag, "settings from before the choice follow Kemenag");
        let m: Settings = serde_json::from_str(r#"{"prayer":{"follow":"muhammadiyah"}}"#).unwrap();
        assert_eq!(m.prayer.follow, PrayerFollow::Muhammadiyah);
        assert!(serde_json::to_string(&m).unwrap().contains(r#""follow":"muhammadiyah""#));
    }

    #[test]
    fn theme_defaults_to_classic() {
        // Files written before themes existed keep the black island.
        let s: Settings = serde_json::from_str(r#"{"idle_style":"eyes"}"#).unwrap();
        assert_eq!(s.theme, Theme::Classic);
        assert_eq!(s.app_font, "Outfit");
        let s: Settings = serde_json::from_str(r#"{"theme":"oyen"}"#).unwrap();
        assert_eq!(s.theme, Theme::Oyen);
        let s: Settings = serde_json::from_str(r#"{"theme":"glass"}"#).unwrap();
        assert_eq!(s.theme, Theme::Glass);
        let s: Settings = serde_json::from_str(r#"{"theme":"pill"}"#).unwrap();
        assert_eq!(s.theme, Theme::Pill);
        let s: Settings = serde_json::from_str(r#"{"theme":"diorama"}"#).unwrap();
        assert_eq!(s.theme, Theme::Diorama);
    }

    #[test]
    fn every_theme_is_written_by_its_name_and_read_back() {
        // No `_` arm: a theme added to the enum stops this compiling until
        // it has its name here, and then the loop below asks for it.
        let name = |t: Theme| match t {
            Theme::Classic => "classic",
            Theme::Oyen => "oyen",
            Theme::Glass => "glass",
            Theme::Pill => "pill",
            Theme::Diorama => "diorama",
            Theme::Minimal => "minimal",
            Theme::Sakura => "sakura",
            Theme::Noel => "noel",
            Theme::Kuromi => "kuromi",
            Theme::Honey => "honey",
        };
        for theme in [Theme::Classic, Theme::Oyen, Theme::Glass, Theme::Pill, Theme::Diorama, Theme::Minimal, Theme::Sakura, Theme::Noel, Theme::Kuromi, Theme::Honey] {
            let s = Settings { theme, ..Settings::default() };
            let j = serde_json::to_string(&s).unwrap();
            assert!(j.contains(&format!(r#""theme":"{}""#, name(theme))), "{theme:?}: {j}");
            let back: Settings = serde_json::from_str(&j).unwrap();
            assert_eq!(back, s, "{theme:?}");
            // It survives the clean-up a loaded file goes through.
            assert_eq!(back.sanitized().theme, theme);
        }
        // A theme this version doesn't know is not read as another one: the
        // file doesn't parse, and `store::load_json` sets it aside for its
        // backup (or the defaults), as it does a damaged file.
        assert!(serde_json::from_str::<Settings>(r#"{"theme":"snowglobe"}"#).is_err());
    }

    #[test]
    fn sanitize_clamps() {
        let s = Settings { expanded_width: 5000.0, hover_delay_ms: 99999, ..Default::default() }.sanitized();
        assert_eq!(s.expanded_width, 900.0);
        assert_eq!(s.hover_delay_ms, 2000);
    }

    #[test]
    fn migrates_old_hover_default_once() {
        let s: Settings = serde_json::from_str(r#"{"hover_delay_ms":140}"#).unwrap();
        assert_eq!(s.settings_version, 0);
        let s = s.sanitized();
        assert_eq!((s.hover_delay_ms, s.settings_version), (220, SETTINGS_VERSION));
        // A user's own choice is kept, and a current file isn't touched.
        let s: Settings = serde_json::from_str(r#"{"hover_delay_ms":90}"#).unwrap();
        assert_eq!(s.sanitized().hover_delay_ms, 90);
        let s: Settings = serde_json::from_str(r#"{"settings_version":2,"hover_delay_ms":140}"#).unwrap();
        assert_eq!(s.sanitized().hover_delay_ms, 140);
    }

    #[test]
    fn files_with_clipboard_history_still_load_and_drop_it() {
        // Files from 0.2.8 and before hold the key: it's ignored, and gone after a save.
        let s = serde_json::from_str::<Settings>(r#"{"settings_version":4,"clipboard_history":true,"theme":"oyen"}"#).unwrap().sanitized();
        assert_eq!(s.theme, Theme::Oyen);
        assert!(!serde_json::to_string(&s).unwrap().contains("clipboard"));
        // A Clipboard start page from before 0.2.7 opens Music.
        let s = serde_json::from_str::<Settings>(r#"{"settings_version":3,"start_page":"clipboard"}"#).unwrap().sanitized();
        assert_eq!((s.start_page.as_str(), s.settings_version), ("media", SETTINGS_VERSION));
    }

    #[test]
    fn system_migrates_once_without_changing_other_tabs() {
        for on in [false, true] {
            let mut old = Settings { settings_version: 7, hidden_tabs: vec!["media".into(), "addons".into()], ..Settings::default() };
            old.set_addon("system", on);
            let mut current = old.sanitized();
            assert_eq!(current.system_on(), on);
            assert_eq!(current.system_history_on(), on);
            assert!(current.hidden_tabs.iter().any(|t| t == "media"));
            assert!(!current.hidden_tabs.iter().any(|t| t == "addons"));
            if on {
                current.hidden_tabs.push("system".into());
            } else {
                current.hidden_tabs.retain(|t| t != "system");
            }
            assert_eq!(current.sanitized().system_on(), !on);
        }
    }

    #[test]
    fn system_history_counts_only_while_system_is_on() {
        // Off by default, so nothing reads the counters at rest; its history
        // switch keeps its default for when it is switched on.
        let mut s = Settings::default();
        assert!(!s.system_on() && s.system_history && !s.system_history_on());
        s.hidden_tabs.retain(|tab| tab != "system");
        assert!(s.system_on() && s.system_history_on());
        s.system_history = false;
        assert!(!s.system_history_on());
        // Files from before have no System switch: off.
        let old: Settings = serde_json::from_str(r#"{"settings_version":4,"system_history":true}"#).unwrap();
        assert!(!old.sanitized().system_on());
    }

    #[test]
    fn migrates_old_collapse_grace_once() {
        // Files from 0.1.7 and earlier hold the old 380 ms grace.
        let s = serde_json::from_str::<Settings>(r#"{"settings_version":2,"collapse_delay_ms":380}"#).unwrap().sanitized();
        assert_eq!((s.collapse_delay_ms, s.settings_version), (0, SETTINGS_VERSION));
        let s = serde_json::from_str::<Settings>(r#"{"collapse_delay_ms":380,"hover_delay_ms":140}"#).unwrap().sanitized();
        assert_eq!((s.collapse_delay_ms, s.hover_delay_ms), (0, 220));
        // A grace the user chose is kept, a current file isn't touched, and 0 stays 0.
        let s: Settings = serde_json::from_str(r#"{"settings_version":2,"collapse_delay_ms":600}"#).unwrap();
        assert_eq!(s.sanitized().collapse_delay_ms, 600);
        let s: Settings = serde_json::from_str(r#"{"settings_version":3,"collapse_delay_ms":380}"#).unwrap();
        assert_eq!(s.sanitized().collapse_delay_ms, 380);
        assert_eq!(Settings::default().sanitized().collapse_delay_ms, 0);
        // A file from a newer Poni keeps its version.
        let s: Settings = serde_json::from_str(r#"{"settings_version":9}"#).unwrap();
        assert_eq!(s.sanitized().settings_version, 9);
    }

    #[test]
    fn game_stats_and_full_screen_choice_follow_each_other() {
        // Turning on game readout keeps the island on top of fullscreen apps.
        let before = Settings { game_stats: false, hide_in_fullscreen: true, ..Settings::default() };
        let mut s = Settings { game_stats: true, ..before.clone() };
        s.pair_game_stats(&before);
        assert!(s.game_stats && !s.hide_in_fullscreen);
        // Picking Hide afterwards turns the readout off.
        let before = s.clone();
        let mut s = Settings { hide_in_fullscreen: true, ..before.clone() };
        s.pair_game_stats(&before);
        assert!(!s.game_stats && s.hide_in_fullscreen);
        // Stay on top alone, and the readout off, change nothing.
        let before = Settings { game_stats: false, hide_in_fullscreen: false, ..Settings::default() };
        let mut s = before.clone();
        s.pair_game_stats(&before);
        assert_eq!(s, before);
        // A hand-edited file with both on keeps the readout, when changed
        // and when loaded.
        let mut s = Settings { game_stats: true, ..Settings::default() };
        s.pair_game_stats(&Settings::default());
        assert!(s.game_stats && !s.hide_in_fullscreen);
        let s: Settings = serde_json::from_str(r#"{"game_stats":true,"hide_in_fullscreen":true}"#).unwrap();
        let s = s.sanitized();
        assert!(s.game_stats && !s.hide_in_fullscreen);
    }

    #[test]
    fn obsolete_peek_settings_do_not_change_the_game_overlay() {
        for old in [r#"{"game_stats":true,"game_peek":true}"#, r#"{"game_stats":true,"game_readout":"peek"}"#] {
            let s: Settings = serde_json::from_str(old).unwrap();
            assert!(s.game_stats);
            assert!(serde_json::to_value(s).unwrap().get("game_peek").is_none());
        }
    }

    #[test]
    fn the_island_sits_in_the_middle_until_dragged() {
        assert_eq!(Settings::default().island_x, None);
        // Files from before the drag, and hand-edited ones, stay on screen.
        let old: Settings = serde_json::from_str(r#"{"settings_version":4}"#).unwrap();
        assert_eq!(old.sanitized().island_x, None);
        let far: Settings = serde_json::from_str(r#"{"island_x":3.5}"#).unwrap();
        assert_eq!(far.sanitized().island_x, Some(1.0));
        let moved: Settings = serde_json::from_str(r#"{"island_x":0.8}"#).unwrap();
        assert_eq!(moved.sanitized().island_x, Some(0.8));
    }

    #[test]
    fn the_island_never_steps_aside() {
        assert!(!Settings::default().step_aside);
        // 0.2.4 and 0.2.5 saved Step aside, their default: the island stays now.
        let old: Settings = serde_json::from_str(r#"{"settings_version":3,"step_aside":true}"#).unwrap();
        assert!(!old.sanitized().step_aside);
    }

    #[test]
    fn the_ai_tab_hides_nothing_and_keeps_notices_off_until_asked() {
        let u = Settings::default().usage;
        assert_eq!(u, UsageSettings { hidden: vec![], added: vec![], notices: false, near_pct: 80 });
        // Files from before the AI tab, and a hand-written half, fill the rest.
        let old: Settings = serde_json::from_str(r#"{"settings_version":4}"#).unwrap();
        assert_eq!(old.usage, u);
        let s: Settings = serde_json::from_str(r#"{"usage":{"notices":true,"hidden":["codex","future"]}}"#).unwrap();
        assert!(s.usage.notices && s.usage.added.is_empty());
        assert_eq!(s.usage.near_pct, 80);
        // A newer Studio's service stays hidden when this one saves the file.
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.usage.hidden, ["codex", "future"]);
    }

    #[test]
    fn notifications_switched_off_as_an_add_on_stays_off() {
        // Until 0.2.24 Notifications was an add-on, off by default. One switched
        // off by hand stays off, as a hidden tab.
        let s = serde_json::from_str::<Settings>(r#"{"settings_version":4,"addons":{"notifications":false,"sholat":true}}"#).unwrap().sanitized();
        assert_eq!(s.hidden_tabs, ["notifications", "system"]);
        assert!(s.addon_on("sholat"));
        // Switched on, or never touched: on, like everyone's now.
        for file in [r#"{"settings_version":4,"addons":{"notifications":true}}"#, r#"{"settings_version":4}"#] {
            let s = serde_json::from_str::<Settings>(file).unwrap().sanitized();
            assert_eq!(s.hidden_tabs, ["system"], "{file}");
        }
        // Once only: after that, the tabs row is its switch.
        let s = serde_json::from_str::<Settings>(r#"{"settings_version":5,"addons":{"notifications":false}}"#).unwrap().sanitized();
        assert_eq!(s.hidden_tabs, ["system"]);
    }

    #[test]
    fn every_tab_shows_until_hidden() {
        assert_eq!(Settings::default().hidden_tabs, ["system"]);
        // Files from before, and a newer Studio's tab, which stays hidden
        // when this one saves the file.
        let old: Settings = serde_json::from_str(r#"{"settings_version":4}"#).unwrap();
        assert_eq!(old.hidden_tabs, ["system"]);
        let s: Settings = serde_json::from_str(r#"{"hidden_tabs":["today","future"]}"#).unwrap();
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.hidden_tabs, ["today", "future"]);
    }

    #[test]
    fn ielts_talks_ngegas_until_told_otherwise() {
        assert_eq!(Settings::default().ielts_spice, Spice::Ngegas);
        let s: Settings = serde_json::from_str(r#"{"ielts_spice":"gaul"}"#).unwrap();
        assert_eq!(s.ielts_spice, Spice::Gaul);
        // A spice from a newer version is the default.
        let s: Settings = serde_json::from_str(r#"{"ielts_spice":"pedas"}"#).unwrap();
        assert_eq!(s.ielts_spice, Spice::Ngegas);
        assert!(serde_json::to_string(&Settings::default()).unwrap().contains(r#""ielts_spice":"ngegas""#));
    }

    #[test]
    fn start_folder_icons_are_optional_and_survive_reload() {
        let mut slot: StartSlot = serde_json::from_str(r#"{"folder":"Ảnh","paths":["a","b"]}"#).unwrap();
        assert_eq!(slot.icon, StartIcon::Apps);
        slot.icon = StartIcon::Camera;
        let saved = serde_json::to_string(&slot).unwrap();
        assert_eq!(serde_json::from_str::<StartSlot>(&saved).unwrap(), slot);
        assert_eq!(serde_json::from_str::<StartSlot>(&saved.replace("camera", "unknown")).unwrap().icon, StartIcon::Apps);
    }

    #[test]
    fn roundtrip() {
        let s = Settings { app_font: "Dancing Script".into(), ..Settings::default() };
        let j = serde_json::to_string_pretty(&s).unwrap();
        let back: Settings = serde_json::from_str(&j).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn record_choices_default_and_round_trip() {
        // Files from before the Record page get its defaults: this screen, the microphone.
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.record, RecordSettings::default());
        assert_eq!(s.record.inputs(), crate::recorder::Inputs { camera: false, microphone: true, system_audio: false });
        let mut s = Settings::default();
        s.record = RecordSettings { target: crate::recorder::Target::Area, camera: true, microphone: false, system_audio: true };
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains(r#""record":{"target":"area","camera":true,"microphone":false,"system_audio":true}"#), "{j}");
        let back: Settings = serde_json::from_str(&j).unwrap();
        assert_eq!(back.record, s.record);
    }
}
