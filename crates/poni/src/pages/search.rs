//! Search (fork): type, and the apps and Settings pages that match are
//! listed; Enter or a click opens one. An app can be uninstalled from its
//! row (two clicks, the second one sure). Alt+Space opens this page.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::search::{self, Kind};
use crate::state::AppState;
use crate::ui::{wid, wid_n, KeyInput, PillStyle, Ui};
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

// File results arrive asynchronously. Follow the selected target if rows move.
fn selection(hits: &[search::Entry], selected: &mut Option<(Kind, String)>, moves: i32) -> Option<usize> {
    let current = selected.as_ref().map_or(Some(0), |(kind, target)| {
        hits.iter().position(|e| e.kind == *kind && e.target == *target)
    });
    if hits.is_empty() || current.is_none() {
        *selected = None;
        return None;
    }
    let i = (current? as i32 + moves).clamp(0, hits.len() as i32 - 1) as usize;
    if moves != 0 {
        *selected = Some((hits[i].kind, hits[i].target.clone()));
    }
    Some(i)
}

fn open(st: &mut AppState, entry: &search::Entry) {
    search::open(entry);
    st.ui.search_input.clear();
    st.ui.search_selection = None;
    st.ui.search_arm = None;
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let accent = st.accent;
    let input = wid("search.input");
    if st.ui.search_focus {
        st.ui.search_focus = false;
        st.ui.search_selection = None;
        st.ui.search_arm = None;
        ui.focus_input(input, &st.ui.search_input);
    }
    let mut moves = 0;
    if ui.input.focused == Some(input) {
        for key in &ui.input.keys {
            match key {
                KeyInput::Up => moves -= 1,
                KeyInput::Down => moves += 1,
                KeyInput::Char(_) | KeyInput::Backspace | KeyInput::Delete => moves = 0,
                KeyInput::Enter | KeyInput::Escape => break,
                _ => {}
            }
        }
    }
    let r = Rect::new(area.x, area.y, area.w, INPUT_H);
    let resp = ui.text_input_row(input, r, &mut st.ui.search_input, "Search apps, settings and files", 1024, accent, Some(Icon::Search));
    if resp.changed || resp.cancelled || moves != 0 {
        st.ui.search_arm = None;
    }
    if resp.changed {
        st.ui.search_selection = None;
        search::files(&st.ui.search_input);
    }
    let hits = search::query(&st.ui.search_input, MAX_ROWS);
    let selected = selection(&hits, &mut st.ui.search_selection, moves);
    if resp.submitted && !resp.cancelled {
        if let Some(i) = selected {
            open(st, &hits[i]);
            return;
        }
    }
    let mut y = area.y + INPUT_H + GAP;
    if hits.is_empty() {
        let hint = if st.ui.search_input.trim().is_empty() { "Type to search. ↑ ↓ to select, Enter to open." } else { "Nothing found" };
        ui.c.text(hint, Rect::new(area.x + 4.0, y, area.w, ROW_H), &TextStyle::footnote().color(palette::TEXT_DIM));
        return;
    }
    for (i, e) in hits.iter().enumerate() {
        let row = Rect::new(area.x, y, area.w, ROW_H - 2.0);
        let resp = ui.button(wid_n("search.row", i as u64), row);
        if selected == Some(i) {
            ui.c.fill_rrect(row, 8.0, accent.with_alpha(0.18));
            ui.c.stroke_rrect(row.inset(0.5, 0.5), 8.0, accent.with_alpha(0.6), 1.0);
        } else if resp.hovered {
            ui.c.fill_rrect(row, 8.0, palette::SURFACE_HOVER);
        }
        let icon = match e.kind { Kind::App => Icon::Open, Kind::Setting => Icon::Sliders, Kind::File => Icon::File, Kind::ThisPc => Icon::Search };
        let image = if e.kind == Kind::App { crate::dock_host::app_icon(&e.target) } else { None };
        if let Some(img) = image {
            ui.c.image(&img, Rect::new(row.x + 6.0, row.center().y - 11.0, 22.0, 22.0), 4.0);
        } else {
            ui.c.icon(icon, Rect::new(row.x + 10.0, row.center().y - 8.0, 16.0, 16.0), palette::TEXT_DIM);
        }
        let armed = e.kind == Kind::App && st.ui.search_arm.as_deref() == Some(e.name.as_str());
        let right = if armed { 88.0 } else if e.kind == Kind::App { 42.0 } else { 70.0 };
        ui.c.text(&e.name, Rect::new(row.x + 34.0, row.y, row.w - 34.0 - right, row.h), &TextStyle::footnote().weight(Weight::Semibold));
        if e.kind == Kind::File {
            ui.c.text("File", Rect::new(row.right() - 66.0, row.y, 58.0, row.h), &TextStyle::caption().color(palette::TEXT_FAINT).right());
        } else if e.kind == Kind::Setting {
            ui.c.text("Settings", Rect::new(row.right() - 66.0, row.y, 58.0, row.h), &TextStyle::caption().color(palette::TEXT_FAINT).right());
        } else if e.kind == Kind::App {
            let id = wid_n("search.uninstall", i as u64);
            if armed {
                let pill = Rect::new(row.right() - 82.0, row.y + 3.0, 76.0, row.h - 6.0);
                if ui.pill(id, pill, "Uninstall?", None, PillStyle::Primary(palette::RED)).clicked {
                    search::uninstall(&e.name);
                    st.ui.search_arm = None;
                }
            } else {
                let r = Rect::new(row.right() - 34.0, row.y + 1.0, 30.0, 30.0);
                let delete = ui.icon_button(id, r, Icon::Trash, palette::RED, 17.0);
                if delete.hovered {
                    super::action_tip(ui, r, "Uninstall");
                }
                if delete.clicked {
                    st.ui.search_arm = Some(e.name.clone());
                }
            }
        }
        if resp.clicked {
            open(st, e);
        }
        y += ROW_H;
    }
}

#[test]
fn arrows_follow_the_selected_app_and_never_submit_a_replacement() {
    let mut hits = ["Editor", "Excel"].map(|name| search::Entry {
        name: name.into(), kind: Kind::App, target: format!("{name}.lnk"),
    });
    let mut selected = None;
    assert_eq!(selection(&hits, &mut selected, -1), Some(0));
    assert_eq!(selection(&hits, &mut selected, 1), Some(1));
    assert_eq!(selection(&hits, &mut selected, 1), Some(1));
    hits.reverse();
    assert_eq!(selection(&hits, &mut selected, 0), Some(0));
    assert_eq!(selection(&hits[1..], &mut selected, 0), None);
    assert_eq!(selection(&[], &mut selected, 1), None);
}

#[cfg(windows)]
#[test]
#[ignore = "requires PONI_TEST_ICON_EXE pointing to a real application with a matching Start shortcut"]
fn search_recent_portable_application() {
    use windows::Win32::Foundation::{HWND, RECT};
    let _com = crate::services::http::MtaGuard::new();
    let target = std::env::var("PONI_TEST_ICON_EXE").unwrap();
    let path = std::path::Path::new(&target);
    assert!(path.is_file());
    let name = path.file_stem().unwrap().to_str().unwrap();
    let exe = path.file_name().unwrap().to_str().unwrap();
    search::index_for_test();
    let link = search::shortcut(name).unwrap();
    assert!(std::path::Path::new(&link).is_file());
    for q in [name.chars().take(3).collect(), name.to_lowercase(), exe.to_string(), exe.to_uppercase(), format!("\"{exe}\"")] {
        assert!(search::apps(&q).iter().any(|e| e.target == link), "All apps: {q}");
        let hits = search::query(&q, MAX_ROWS);
        assert!(hits.iter().any(|e| e.target == link), "Search: {q}");
        println!("{q}: found in Search and All apps");
    }
    let mut gfx = crate::gfx::Gfx::new(96.0, HWND::default()).unwrap().software_only();
    gfx.set_surface(520, 160).unwrap();
    let area = RECT { left: 0, top: 0, right: 520, bottom: 160 };
    for (q, file) in [(exe.to_string(), "search-exe.png"), (format!("\"{target}\""), "search-path.png")] {
        let mut st = AppState::new(Default::default(), Default::default());
        st.ui.search_focus = true;
        let mut input = crate::ui::Input::default();
        input.keys.extend(q.chars().map(KeyInput::Char));
        gfx.request_capture(area);
        let mut canvas = gfx.begin(area).unwrap();
        canvas.fill_rect(Rect::new(0.0, 0.0, 520.0, 160.0), poni_core::look::NOEL.ground);
        let mut hits = Vec::new();
        let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, 0.0);
        draw(&mut ui, &mut st, Rect::new(10.0, 8.0, 500.0, 144.0));
        gfx.end().unwrap();
        assert_eq!(st.ui.search_input, q);
        let expected = if q.starts_with('"') { &target } else { &link };
        assert_eq!(&search::query(&st.ui.search_input, MAX_ROWS)[0].target, expected);
        assert_eq!(&search::apps(&q)[0].target, expected);
        let mut pixels = gfx.take_capture();
        if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
            for p in pixels.chunks_exact_mut(4) { p.swap(0, 2); }
            crate::png::save_rgba(std::path::Path::new(&dir).join(file), 520, 160, &pixels).unwrap();
        }
        println!("Rendered {} chars, first result matched", q.chars().count());
    }
}

#[cfg(windows)]
#[test]
#[ignore = "uses the Windows software renderer and a private search index"]
fn notch_search_keys_and_uninstall_hover() {
    use crate::ui::Input;
    use windows::Win32::Foundation::{HWND, RECT};
    search::seed_test_apps();
    let mut st = AppState::new(Default::default(), Default::default());
    st.ui.search_focus = true;
    st.accent = poni_core::look::NOEL_ACCENT;
    let mut gfx = crate::gfx::Gfx::new(96.0, HWND::default()).unwrap().software_only();
    gfx.set_surface(520, 232).unwrap();
    let area = RECT { left: 0, top: 0, right: 520, bottom: 232 };
    let mut input = Input::default();
    let mut hits = Vec::new();
    let entries = search::query("C", MAX_ROWS);
    assert_eq!(entries[1].kind, Kind::App);
    // Synthetic shortcuts are relative paths. The shell rejects them before launch.
    assert!(std::path::Path::new(&entries[1].target).is_relative());
    for (frame, key) in [KeyInput::Char('C'), KeyInput::Down, KeyInput::Up, KeyInput::Down, KeyInput::Enter].into_iter().enumerate() {
        input.keys.push(key);
        if frame == 1 {
            input.mouse = hits.iter().find(|h: &&crate::ui::Hit| h.id == wid_n("search.uninstall", 0)).map(|h| h.rect.center());
            assert!(input.mouse.is_some());
        }
        hits.clear();
        gfx.request_capture(area);
        let mut canvas = gfx.begin(area).unwrap();
        canvas.fill_rect(Rect::new(0.0, 0.0, 520.0, 232.0), poni_core::look::NOEL.ground);
        let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, frame as f64);
        draw(&mut ui, &mut st, Rect::new(10.0, 8.0, 500.0, 216.0));
        gfx.end().unwrap();
        let mut pixels = gfx.take_capture();
        if frame == 1 {
            if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
                for p in pixels.chunks_exact_mut(4) { p.swap(0, 2); }
                crate::png::save_rgba(std::path::Path::new(&dir).join("search.png"), 520, 232, &pixels).unwrap();
            }
        }
        if (1..=3).contains(&frame) {
            assert_eq!(st.ui.search_selection.as_ref().unwrap().1, entries[frame % 2].target);
        }
        input.end_frame();
    }
    assert!(st.ui.search_input.is_empty() && st.ui.search_selection.is_none());
    assert_eq!(search::query("", 1)[0].target, entries[1].target);
}
