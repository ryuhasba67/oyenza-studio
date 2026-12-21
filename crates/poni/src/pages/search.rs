//! Search (fork): type, and the apps and Settings pages that match are
//! listed; Enter or a click opens one. An app can be uninstalled from its
//! row (two clicks, the second one sure). Alt+Space opens this page.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::search::{self, Kind};
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use poni_core::geom::{palette, Rect};

const INPUT_H: f32 = 36.0;
const ROW_H: f32 = 34.0;
const GAP: f32 = 8.0;
const MAX_ROWS: usize = 10;

pub fn height(st: &AppState) -> f32 {
    let rows = search::query(&st.ui.search_input, MAX_ROWS).len().max(1) as f32;
    INPUT_H + GAP + rows * ROW_H
}

pub fn next_wake(_st: &AppState) -> Option<f64> {
    None
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let accent = st.accent;
    let input = wid("search.input");
    if st.ui.search_focus {
        st.ui.search_focus = false;
        ui.focus_input(input, &st.ui.search_input);
    }
    let r = Rect::new(area.x, area.y, area.w, INPUT_H);
    let resp = ui.text_input_row(input, r, &mut st.ui.search_input, "Search apps, settings and files", 60, accent, Some(Icon::Search));
    if resp.changed {
        st.ui.search_arm = None;
        search::files(&st.ui.search_input);
    }
    let hits = search::query(&st.ui.search_input, MAX_ROWS);
    if resp.submitted {
        if let Some(first) = hits.first() {
            search::open(first);
            st.ui.search_input.clear();
        }
    }
    let mut y = area.y + INPUT_H + GAP;
    if hits.is_empty() {
        let hint = if st.ui.search_input.trim().is_empty() { "Type to search. Enter opens the first match." } else { "Nothing found" };
        ui.c.text(hint, Rect::new(area.x + 4.0, y, area.w, ROW_H), &TextStyle::footnote().color(palette::TEXT_DIM));
        return;
    }
    for (i, e) in hits.iter().enumerate() {
        let row = Rect::new(area.x, y, area.w, ROW_H - 2.0);
        let resp = ui.button(wid_n("search.row", i as u64), row);
        if resp.hovered || i == 0 {
            ui.c.fill_rrect(row, 8.0, palette::SURFACE_HOVER);
        }
        let icon = match e.kind { Kind::App => Icon::Open, Kind::Setting => Icon::Sliders, Kind::File => Icon::File };
        ui.c.icon(icon, Rect::new(row.x + 10.0, row.center().y - 8.0, 16.0, 16.0), palette::TEXT_DIM);
        let right = if e.kind == Kind::App { 96.0 } else { 70.0 };
        ui.c.text(&e.name, Rect::new(row.x + 34.0, row.y, row.w - 34.0 - right, row.h), &TextStyle::footnote().weight(Weight::Semibold));
        if e.kind == Kind::Setting {
            ui.c.text("Settings", Rect::new(row.right() - 66.0, row.y, 58.0, row.h), &TextStyle::caption().color(palette::TEXT_FAINT).right());
        } else if e.kind == Kind::App {
            let armed = st.ui.search_arm.as_deref() == Some(e.name.as_str());
            let (label, style) = if armed { ("Sure?", PillStyle::Primary(palette::RED)) } else { ("Uninstall", PillStyle::Utility) };
            let pill = Rect::new(row.right() - 88.0, row.y + 3.0, 82.0, row.h - 6.0);
            if ui.pill(wid_n("search.uninstall", i as u64), pill, label, None, style).clicked {
                if armed {
                    search::uninstall(&e.name);
                    st.ui.search_arm = None;
                } else {
                    st.ui.search_arm = Some(e.name.clone());
                }
            }
        }
        if resp.clicked {
            search::open(e);
            st.ui.search_input.clear();
        }
        y += ROW_H;
    }
}
