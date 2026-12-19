//! Home: the Oyenza tab's page in this fork. One look at the time, the
//! weather, what is playing, the PC's load and the tasks still open.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::Ui;
use poni_core::datetime::{fmt_clock, fmt_date_short};
use poni_core::geom::{palette, Rect};

const HEIGHT: f32 = 150.0;
const TOP_H: f32 = 52.0;
const PLAY_H: f32 = 40.0;
const GAP: f32 = 10.0;
const CHIP_H: f32 = 36.0;

pub fn height(_st: &AppState) -> f32 {
    HEIGHT
}

pub fn next_wake(_st: &AppState) -> Option<f64> {
    None
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let area = Rect::new(area.x, area.y, area.w, HEIGHT);
    let dim = TextStyle::footnote().color(palette::TEXT_DIM);

    // ---- Time and date on the left, the weather on the right.
    let top = Rect::new(area.x, area.y, area.w, TOP_H);
    let time = fmt_clock(&st.local, st.settings.use_24h);
    ui.c.text(&time, Rect::new(top.x, top.y, top.w * 0.6, 32.0), &TextStyle::display().weight(Weight::Semibold).tabular());
    ui.c.text(&fmt_date_short(&st.local), Rect::new(top.x, top.y + 32.0, top.w * 0.6, 18.0), &dim);
    if let Some(w) = st.weather {
        let right = top.right();
        ui.c.icon(w.sky.icon(), Rect::new(right - 110.0, top.y + 6.0, 24.0, 24.0), palette::TEXT);
        let deg = format!("{}°", w.temp_c);
        ui.c.text(&deg, Rect::new(right - 80.0, top.y + 2.0, 80.0, 32.0), &TextStyle::headline().weight(Weight::Semibold).tabular().right());
        ui.c.text("Ha Dong", Rect::new(right - 110.0, top.y + 32.0, 110.0, 18.0), &dim.clone().right());
    }

    // ---- What is playing.
    let play = Rect::new(area.x, area.y + TOP_H + GAP, area.w, PLAY_H);
    ui.c.fill_rrect(play, 10.0, palette::SURFACE_HOVER);
    let art = Rect::new(play.x + 6.0, play.y + 6.0, PLAY_H - 12.0, PLAY_H - 12.0);
    match st.media.as_ref() {
        Some(m) => {
            match m.art.as_ref() {
                Some(img) => ui.c.image(img, art, 6.0),
                None => ui.c.icon(Icon::Music, art.inset(3.0, 3.0), palette::TEXT_DIM),
            }
            let x = art.right() + 10.0;
            let w = play.right() - x - 10.0;
            let line = if m.artist.is_empty() { m.title.clone() } else { format!("{} · {}", m.title, m.artist) };
            ui.c.text(&line, Rect::new(x, play.y, w, play.h), &TextStyle::body().weight(Weight::Semibold));
        }
        None => {
            ui.c.icon(Icon::Music, art.inset(3.0, 3.0), palette::TEXT_FAINT);
            ui.c.text("Nothing playing", Rect::new(art.right() + 10.0, play.y, play.w - art.w - 24.0, play.h), &dim);
        }
    }

    // ---- Chips: battery (or CPU), memory and open tasks.
    let open = st.store.tasks.tasks.iter().filter(|t| !t.done).count();
    let mut chips: Vec<(Icon, String)> = Vec::new();
    if st.power.has_battery {
        chips.push((Icon::Battery, format!("{}%", st.power.percent)));
    }
    if st.stats.valid {
        chips.push((Icon::Cpu, format!("CPU {:.0}%", st.stats.cpu * 100.0)));
        let mem = if st.stats.mem_total > 0 { st.stats.mem_used as f64 / st.stats.mem_total as f64 * 100.0 } else { 0.0 };
        chips.push((Icon::Memory, format!("RAM {mem:.0}%")));
    }
    chips.push((Icon::ListChecks, format!("{open} open")));
    let y = play.bottom() + GAP;
    let cw = (area.w - GAP * (chips.len() as f32 - 1.0)) / chips.len() as f32;
    for (i, (icon, label)) in chips.iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * (cw + GAP), y, cw, CHIP_H);
        ui.c.fill_rrect(r, 10.0, palette::SURFACE_HOVER);
        ui.c.icon(*icon, Rect::new(r.x + 10.0, r.center().y - 8.0, 16.0, 16.0), palette::TEXT_DIM);
        ui.c.text(label, Rect::new(r.x + 32.0, r.y, r.w - 36.0, r.h), &TextStyle::footnote().weight(Weight::Semibold).tabular());
    }
}
