//! Home: the Oyenza tab's page in this fork. One look at the time, the
//! weather and the days ahead, what is playing, the PC's load and the tasks
//! still open.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::Ui;
use poni_core::datetime::{fmt_clock, fmt_date_short, WEEKDAY_SHORT};
use poni_core::geom::{palette, Rect};

const TOP_H: f32 = 58.0;
const FORECAST_H: f32 = 66.0;
const PLAY_H: f32 = 42.0;
const CHIP_H: f32 = 54.0;
const GAP: f32 = 8.0;
const R: f32 = 12.0;

pub fn height(_st: &AppState) -> f32 {
    TOP_H + GAP + FORECAST_H + GAP + PLAY_H + GAP + CHIP_H
}

pub fn next_wake(_st: &AppState) -> Option<f64> {
    None
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let dim = TextStyle::footnote().color(palette::TEXT_DIM);
    let faint = TextStyle::caption().color(palette::TEXT_FAINT);
    let mut y = area.y;

    // ---- Time and date on the left; the weather now on the right.
    let top = Rect::new(area.x, y, area.w, TOP_H);
    let time = fmt_clock(&st.local, st.settings.use_24h);
    ui.c.text(&time, Rect::new(top.x + 2.0, top.y, top.w * 0.5, 36.0), &TextStyle::display().weight(Weight::Semibold).tabular());
    ui.c.text(&fmt_date_short(&st.local), Rect::new(top.x + 3.0, top.y + 38.0, top.w * 0.5, 18.0), &dim);
    let right = top.right();
    ui.c.text("Dương Nội, Hà Nội", Rect::new(right - 242.0, top.y, 145.0, 38.0), &dim.clone().right());
    if let Some(w) = st.weather {
        ui.c.icon(w.sky.icon(), Rect::new(right - 84.0, top.y + 4.0, 30.0, 30.0), st.accent);
        ui.c.text(&format!("{}°", w.temp_c), Rect::new(right - 92.0, top.y, 92.0, 38.0), &TextStyle::headline().weight(Weight::Semibold).tabular().right());
        let more = format!("Feels {}° · {}% · {} km/h", w.feels_c, w.humidity, w.wind_kmh);
        ui.c.text(&more, Rect::new(right - 210.0, top.y + 40.0, 210.0, 16.0), &faint.clone().right());
    }
    y += TOP_H + GAP;

    // ---- The days ahead.
    let strip = Rect::new(area.x, y, area.w, FORECAST_H);
    ui.c.fill_rrect(strip, R, palette::SURFACE_HOVER);
    match st.weather {
        Some(w) if w.days_n > 0 => {
            let cell = strip.w / w.days_n as f32;
            for (i, d) in w.days[..w.days_n].iter().enumerate() {
                let c = Rect::new(strip.x + i as f32 * cell, strip.y, cell, strip.h);
                let label = if i == 0 { "Today" } else { WEEKDAY_SHORT[d.weekday as usize % 7] };
                if i == 0 { ui.c.fill_rrect(c.inset(3.0, 3.0), 10.0, st.accent.with_alpha(0.13)); }
                let ink = if i == 0 { st.accent } else { palette::TEXT_DIM };
                ui.c.text(label, Rect::new(c.x, c.y + 6.0, c.w, 16.0), &TextStyle::caption().weight(Weight::Semibold).color(ink).center());
                ui.c.icon(d.sky.icon(), Rect::new(c.center().x - 10.0, c.y + 24.0, 20.0, 20.0), ink);
                ui.c.text(&format!("{}° {}°", d.high, d.low), Rect::new(c.x, c.y + 46.0, c.w, 16.0), &TextStyle::caption().tabular().color(palette::TEXT_DIM).center());
            }
        }
        _ => {
            let why = crate::services::weather::problem();
            let text = if why.is_empty() { "Weather loading…".to_owned() } else { format!("Weather: {why}") };
            ui.c.text(&text, Rect::new(strip.x + 8.0, strip.y, strip.w - 16.0, strip.h), &dim.clone().center());
        }
    }
    y += FORECAST_H + GAP;

    // ---- What is playing.
    let play = Rect::new(area.x, y, (area.w - GAP) * 0.5, PLAY_H);
    ui.c.fill_rrect(play, R, palette::SURFACE_HOVER);
    let art = Rect::new(play.x + 6.0, play.y + 6.0, PLAY_H - 12.0, PLAY_H - 12.0);
    match st.media.as_ref() {
        Some(m) => {
            match m.art.as_ref() {
                Some(img) => ui.c.image(img, art, 6.0),
                None => ui.c.icon(Icon::Music, art.inset(3.0, 3.0), palette::TEXT_DIM),
            }
            let x = art.right() + 10.0;
            let w = play.right() - x - 10.0;
            ui.c.text(&m.title, Rect::new(x, play.y + 4.0, w, 18.0), &TextStyle::footnote().weight(Weight::Semibold));
            ui.c.text(&m.artist, Rect::new(x, play.y + 21.0, w, 16.0), &faint);
        }
        None => {
            ui.c.icon(Icon::Music, art.inset(3.0, 3.0), palette::TEXT_FAINT);
            ui.c.text("Nothing playing", Rect::new(art.right() + 10.0, play.y, play.w - art.w - 24.0, play.h), &dim);
        }
    }
    y += PLAY_H + GAP;

    let tasks = Rect::new(play.right() + GAP, play.y, play.w, play.h);
    ui.c.fill_rrect(tasks, R, palette::SURFACE_HOVER);
    let mut pending = st.store.tasks.tasks.iter().filter(|t| !t.done);
    let count = pending.clone().count();
    let next = pending.next().map_or("All caught up", |t| t.text.as_str());
    ui.c.icon(Icon::ListChecks, Rect::new(tasks.x + 12.0, tasks.y + 11.0, 20.0, 20.0), st.accent);
    ui.c.text(&format!("{count} open tasks"), Rect::new(tasks.x + 42.0, tasks.y + 4.0, tasks.w - 50.0, 18.0), &TextStyle::footnote().weight(Weight::Semibold));
    ui.c.text(next, Rect::new(tasks.x + 42.0, tasks.y + 21.0, tasks.w - 50.0, 16.0), &faint);

    let stats = &st.stats;
    let gib = |bytes: u64| bytes as f64 / 1073741824.0;
    let cpu = if stats.cpu_ready { format!("{:.0}%", stats.cpu * 100.0) } else { "—".into() };
    let memory = stats.mem_used as f32 / stats.mem_total.max(1) as f32;
    let disk = stats.disk_free as f32 / stats.disk_total.max(1) as f32;
    let fourth = if st.power.has_battery {
        ("Battery", format!("{}%", st.power.percent), st.power.percent as f32 / 100.0)
    } else {
        ("Uptime", format!("{}h {:02}m", stats.uptime_s / 3600, stats.uptime_s / 60 % 60), 0.0)
    };
    let cards = [
        ("CPU", cpu, stats.cpu),
        ("RAM", format!("{:.1} GB", gib(stats.mem_used)), memory),
        ("Disk free", format!("{:.0} GB", gib(stats.disk_free)), disk),
        fourth,
    ];
    let width = (area.w - 3.0 * GAP) / 4.0;
    for (i, (label, value, ratio)) in cards.into_iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * (width + GAP), y, width, CHIP_H);
        ui.c.fill_rrect(r, R, palette::SURFACE_HOVER);
        ui.c.text(label, Rect::new(r.x + 12.0, y + 4.0, width - 24.0, 16.0), &faint);
        ui.c.text(&value, Rect::new(r.x + 12.0, y + 20.0, width - 24.0, 20.0), &TextStyle::body().weight(Weight::Semibold).tabular());
        if label != "Uptime" {
            let track = Rect::new(r.x + 12.0, y + 44.0, width - 24.0, 3.0);
            ui.c.fill_rrect(track, 1.5, st.accent.with_alpha(0.15));
            ui.c.fill_rrect(Rect { w: track.w * ratio.clamp(0.0, 1.0), ..track }, 1.5, st.accent);
        }
    }
}
