//! Control: volume, the output device, Wi-Fi and Bluetooth, in one tab.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::control::{send, Cmd};
use crate::state::AppState;
use crate::ui::{wid, wid_n, Ui, WidgetId};
use poni_core::geom::{palette, Color, Rect};
use std::cell::Cell;

const ROW_H: f32 = 40.0;
const MAX_DEVICES: usize = 4;
/// The device list is read again this often while the tab is open.
const REFRESH_S: f64 = 4.0;

thread_local! {
    static OUTPUT_PAGE: Cell<usize> = const { Cell::new(0) };
    static OFFSET: Cell<usize> = const { Cell::new(0) };
    static LAST_REFRESH: Cell<f64> = const { Cell::new(f64::NEG_INFINITY) };
    static RELEASED_LEVEL: Cell<Option<(WidgetId, f32, f64)>> = const { Cell::new(None) };
}

pub fn height(_st: &AppState) -> f32 { 244.0 }

pub fn next_wake(st: &AppState) -> Option<f64> {
    let refresh = (!st.power.saver).then(|| LAST_REFRESH.with(Cell::get) + REFRESH_S);
    let expiry = RELEASED_LEVEL.get().map(|(_, _, until)| until).filter(|&t| t > st.now);
    refresh.into_iter().chain(expiry).reduce(f64::min)
}

// The audio worker may still be reporting earlier positions on mouse-up.
// Keep the final thumb and label together until confirmed, with a short
// fallback to the actual device value if the write failed or was rounded.
fn volume_slider(ui: &mut Ui, id: WidgetId, bar: Rect, level: f32, fill: Color) -> (f32, Option<f32>) {
    let mut shown = level;
    if let Some((key, target, until)) = RELEASED_LEVEL.get() {
        if ui.now >= until || (key == id && (level - target).abs() < 0.001) {
            RELEASED_LEVEL.set(None);
        } else if key == id {
            shown = target;
        }
    }
    let scrub = ui.slider(id, bar, shown, fill, true);
    if scrub.began { RELEASED_LEVEL.set(None); }
    if let Some(value) = scrub.released {
        RELEASED_LEVEL.set(Some((id, value, ui.now + 0.20)));
    }
    (scrub.held.or(scrub.released).unwrap_or(shown), scrub.changed)
}

#[test]
#[ignore = "uses the Windows software renderer without changing system audio"]
fn volume_keeps_release_until_audio_confirms_or_times_out() {
    use crate::ui::Input;
    use poni_core::geom::Point;
    use windows::Win32::Foundation::{HWND, RECT};
    for dpi in [96, 120, 144, 192] {
        let mut gfx = crate::gfx::Gfx::new(dpi as f32, HWND::default()).unwrap().software_only();
        let area = RECT { left: 0, top: 0, right: 320 * dpi / 96, bottom: 50 * dpi / 96 };
        gfx.set_surface(area.right, area.bottom).unwrap();
        let bar = Rect::new(10.0, 10.0, 200.0, 6.0);
        let mut input = Input::default();
        let mut draw = |id, level, now, release: bool| {
            input.released = release.then_some((id, Point::new(160.0, 12.0)));
            let mut hits = Vec::new();
            let mut canvas = gfx.begin(area).unwrap();
            let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, now);
            let answer = volume_slider(&mut ui, id, bar, level, palette::TEXT);
            gfx.end().unwrap();
            input.end_frame();
            answer
        };
        assert_eq!(draw(1, 0.1, 1.0, true), (0.75, Some(0.75)));
        assert_eq!(draw(1, 0.3, 1.01, false), (0.75, None));
        assert_eq!(draw(2, 0.4, 1.02, false), (0.4, None));
        assert_eq!(draw(1, 0.75, 1.03, false), (0.75, None));
        assert_eq!(draw(1, 0.5, 1.04, false), (0.5, None));
        assert_eq!(draw(2, 0.1, 2.0, true), (0.75, Some(0.75)));
        assert_eq!(draw(2, 0.1, 2.21, false), (0.1, None));
    }
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    if !st.power.saver && ui.now - LAST_REFRESH.with(Cell::get) >= REFRESH_S {
        LAST_REFRESH.with(|l| l.set(ui.now));
        send(Cmd::Refresh);
    }
    let accent = st.accent;

    // ---- Volume: mute button, bar, percent.
    let master = Rect::new(area.x, area.y, area.w, 50.0);
    ui.c.fill_rrect(master, 14.0, accent.with_alpha(0.13));
    let row = master.inset(7.0, 5.0);
    let mute = Rect::new(row.x, row.y, ROW_H, ROW_H);
    let level = st.volume.level.clamp(0.0, 1.0);
    let icon = if st.volume.muted || level <= 0.0 {
        Icon::VolumeMute
    } else if level < 0.5 {
        Icon::VolumeLow
    } else {
        Icon::Volume
    };
    if ui.icon_button(wid("ctl.mute"), mute, icon, palette::TEXT, 18.0).clicked {
        send(Cmd::ToggleMute);
    }
    let bar = Rect::new(mute.right() + 8.0, row.center().y - 3.0, row.w - ROW_H - 8.0 - 92.0, 6.0);
    let shown_level = if st.volume.muted { 0.0 } else { level };
    let (shown, changed) = volume_slider(ui, wid("ctl.volume"), bar, shown_level, accent);
    if let Some(p) = changed {
        send(Cmd::SetVolume(p));
    }
    let percent = format!("{:.0}%", shown * 100.0);
    ui.c.text(&percent, Rect::new(bar.right() + 8.0, row.y, 44.0, row.h), &TextStyle::footnote().weight(Weight::Semibold).tabular().right());

    let display = Rect::new(row.right() - 34.0, row.y, 34.0, row.h);
    let screen = ui.icon_button(wid("ctl.display"), display, Icon::Screen, palette::TEXT, 17.0);
    if screen.hovered { super::action_tip(ui, display, "Display settings"); }
    if screen.clicked {
        let _ = std::process::Command::new("explorer.exe").arg("ms-settings:display").spawn();
    }

    let width = (area.w - 10.0) * 0.45;
    let left = Rect::new(area.x, master.bottom() + 8.0, width, 134.0);
    let right = Rect::new(left.right() + 10.0, left.y, area.w - width - 10.0, left.h);
    let devices = &st.control.devices;
    let sessions = &st.control.sessions;
    for (panel, title, icon, count, page) in [
        (left, "Output", Icon::Headphones, devices.len(), &OUTPUT_PAGE),
        (right, "App mixer", Icon::Sliders, sessions.len(), &OFFSET),
    ] {
        ui.c.fill_rrect(panel, 14.0, palette::SURFACE_HOVER);
        ui.c.icon(icon, Rect::new(panel.x + 12.0, panel.y + 8.0, 16.0, 16.0), accent);
        ui.c.text(title, Rect::new(panel.x + 36.0, panel.y, panel.w - 94.0, 32.0), &TextStyle::body().weight(Weight::Semibold));
        let pages = count.div_ceil(MAX_DEVICES).max(1);
        let current = page.with(Cell::get) % pages;
        if pages > 1 {
            let next = Rect::new(panel.right() - 57.0, panel.y + 3.0, 52.0, 26.0);
            let (resp, fx) = ui.action(wid(title), next);
            ui.c.fill_rrect(fx.surface(next), 8.0, accent.with_alpha(0.1 * fx.hot + 0.1 * fx.depth));
            if resp.clicked { page.with(|p| p.set((current + 1) % pages)); }
            ui.c.text(&format!("{}/{} ›", current + 1, pages), next, &TextStyle::footnote().center().color(accent));
        }
        if count == 0 {
            let empty = if title == "Output" { "No active output" } else { "Play audio to see apps here" };
            ui.c.text(empty, Rect::new(panel.x + 8.0, panel.y + 36.0, panel.w - 16.0, 76.0), &TextStyle::footnote().center().color(palette::TEXT_DIM));
        }
    }
    let row_at = |panel: Rect, index: usize| Rect::new(panel.x + 6.0, panel.y + 30.0 + (index % MAX_DEVICES) as f32 * 25.0, panel.w - 12.0, 24.0);
    let start = OUTPUT_PAGE.with(Cell::get) % devices.len().div_ceil(MAX_DEVICES).max(1) * MAX_DEVICES;
    for (i, dev) in devices.iter().enumerate().skip(start).take(MAX_DEVICES) {
        let r = row_at(left, i);
        // Hot-plug can reorder this list between mouse-down and mouse-up.
        let (response, fx) = ui.action(wid_n("ctl.dev", wid(&dev.id)), r);
        let alpha = if dev.current { 0.18 } else { 0.09 * fx.hot };
        if alpha > 0.0 { ui.c.fill_rrect(fx.surface(r), 8.0, accent.with_alpha(alpha + 0.08 * fx.depth)); }
        if dev.current { ui.c.icon(Icon::Check, Rect::new(r.right() - 22.0, r.y + 5.0, 14.0, 14.0), accent); }
        ui.c.text(&dev.name, Rect::new(r.x + 8.0, r.y, r.w - 32.0, r.h), &TextStyle::footnote().color(if dev.current { accent } else { palette::TEXT }));
        if response.clicked && !dev.current { send(Cmd::SetDevice(dev.id.clone())); }
    }
    let start = OFFSET.with(Cell::get) % sessions.len().div_ceil(MAX_DEVICES).max(1) * MAX_DEVICES;
    for (i, session) in sessions.iter().enumerate().skip(start).take(MAX_DEVICES) {
        let r = row_at(right, i);
        let id = wid(&session.id);
        let icon = if session.muted { Icon::VolumeMute } else { Icon::Volume };
        if ui.icon_button(wid_n("ctl.session.mute", id), Rect::new(r.x, r.y, 24.0, r.h), icon, accent, 14.0).clicked {
            send(Cmd::Mix(session.id.clone(), None));
        }
        ui.c.text(&session.name, Rect::new(r.x + 28.0, r.y, r.w * 0.45 - 34.0, r.h), &TextStyle::footnote());
        let bar = Rect::new(r.x + r.w * 0.45, r.center().y - 2.5, r.w * 0.55 - 48.0, 5.0);
        let (shown, changed) = volume_slider(ui, wid_n("ctl.session", id), bar, session.level, if session.muted { palette::TEXT_DIM } else { accent });
        if let Some(v) = changed { send(Cmd::Mix(session.id.clone(), Some(v))); }
        ui.c.text(&format!("{:.0}%", shown * 100.0), Rect::new(r.right() - 44.0, r.y, 38.0, r.h), &TextStyle::caption().tabular().right());
    }

    // The separate chevron opens the Windows picker for credentials and pairing.
    let quick = [
        ("Wi-Fi", Icon::Gauge, st.control.wifi, Cmd::ToggleWifi, "ms-availablenetworks:"),
        ("Bluetooth", Icon::Bluetooth, st.control.bluetooth, Cmd::ToggleBluetooth, "ms-settings:bluetooth"),
        ("Mic", Icon::Mic, st.control.mic_muted.map(|m| !m), Cmd::ToggleMic, "ms-settings:sound"),
    ];
    let w = (area.w - 16.0) / 3.0;
    for (i, (name, icon, on, cmd, uri)) in quick.into_iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * (w + 8.0), area.y + 200.0, w, 44.0);
        let active = on == Some(true);
        let ink = if active { accent } else { palette::TEXT_DIM };
        ui.c.fill_rrect(r, 12.0, if active { accent.with_alpha(0.16) } else { palette::SURFACE_HOVER });
        let toggle = Rect { w: w - 36.0, ..r };
        let select = Rect::new(toggle.right(), r.y, 36.0, r.h);
        let (press, fx) = if on.is_some() { ui.action(wid_n("ctl.quick", i as u64), toggle) } else { Default::default() };
        let (more, arrow) = ui.action(wid_n("ctl.choose", i as u64), select);
        for (area, effect) in [(toggle, fx), (select, arrow)] {
            if effect.hot > 0.0 {
                ui.c.fill_rrect(effect.surface(area.inset(2.0, 2.0)), 10.0, ink.with_alpha(0.08 * effect.hot + 0.08 * effect.depth));
            }
        }
        let glyph = fx.icon(Rect::new(r.x + 11.0, r.y + 13.0, 18.0, 18.0));
        if matches!(cmd, Cmd::ToggleWifi) {
            let k = glyph.w / 18.0;
            let dot = poni_core::geom::Point::new(glyph.center().x, glyph.center().y + 6.0 * k);
            ui.c.fill_circle(dot, 1.6, ink);
            for radius in [5.0, 8.5, 12.0] {
                ui.c.arc(dot, radius * k, 0.875, 0.25, ink, 1.5);
            }
        } else {
            ui.c.icon(icon, glyph, ink);
            if on == Some(false) && icon == Icon::Mic {
                let slash = glyph.inset(2.0, 2.0);
                ui.c.line(poni_core::geom::Point::new(slash.x, slash.y), poni_core::geom::Point::new(slash.right(), slash.bottom()), ink, 1.6);
            }
        }
        ui.c.text(name, Rect::new(r.x + 36.0, r.y + 4.0, w - 73.0, 19.0), &TextStyle::footnote().weight(Weight::Semibold));
        let status = match on { Some(true) => "On", Some(false) => "Off", None => "Unavailable" };
        ui.c.text(status, Rect::new(r.x + 36.0, r.y + 22.0, w - 73.0, 16.0), &TextStyle::caption().color(ink));
        ui.c.fill_rect(Rect::new(select.x, r.y + 10.0, 1.0, 24.0), ink.with_alpha(0.25));
        ui.c.text("›", select.offset(1.5 * arrow.depth, 0.0), &TextStyle::headline().center().color(ink));
        if press.clicked { send(cmd); }
        if more.clicked {
            let _ = std::process::Command::new("explorer.exe").arg(uri).spawn();
        }
    }
}
