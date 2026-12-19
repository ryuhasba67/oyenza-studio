//! Control: volume, the output device, Wi-Fi and Bluetooth, in one tab.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::control::{send, Cmd};
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use poni_core::geom::{palette, Rect};
use std::cell::Cell;

const ROW_H: f32 = 34.0;
const DEVICE_H: f32 = 30.0;
const GAP: f32 = 10.0;
const LABEL_H: f32 = 18.0;
const MAX_DEVICES: usize = 5;
/// The device list is read again this often while the tab is open.
const REFRESH_S: f64 = 4.0;

thread_local! {
    static LAST_REFRESH: Cell<f64> = const { Cell::new(f64::NEG_INFINITY) };
}

fn shown(st: &AppState) -> usize {
    st.control.devices.len().min(MAX_DEVICES)
}

pub fn height(st: &AppState) -> f32 {
    let devices = shown(st) as f32;
    ROW_H + GAP + ROW_H + GAP + LABEL_H + devices.max(1.0) * DEVICE_H
}

pub fn next_wake(_st: &AppState) -> Option<f64> {
    None
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    if ui.now - LAST_REFRESH.with(Cell::get) > REFRESH_S {
        LAST_REFRESH.with(|l| l.set(ui.now));
        send(Cmd::Refresh);
    }
    let accent = st.accent;

    // ---- Volume: mute button, bar, percent.
    let row = Rect::new(area.x, area.y, area.w, ROW_H);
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
    let bar = Rect::new(mute.right() + 8.0, row.center().y - 3.0, row.w - ROW_H - 8.0 - 52.0, 6.0);
    let shown_level = if st.volume.muted { 0.0 } else { level };
    let scrub = ui.progress_bar(wid("ctl.volume"), bar, shown_level, accent, true);
    if let Some(p) = scrub.held {
        send(Cmd::SetVolume(p));
    }
    let percent = format!("{:.0}%", scrub.held.unwrap_or(shown_level) * 100.0);
    ui.c.text(&percent, Rect::new(bar.right() + 8.0, row.y, 44.0, row.h), &TextStyle::footnote().weight(Weight::Semibold).tabular().right());

    // ---- Radios.
    let y = row.bottom() + GAP;
    let half = (area.w - GAP) / 2.0;
    let radios = [("Wi-Fi", st.control.wifi, Cmd::ToggleWifi, "ctl.wifi"), ("Bluetooth", st.control.bluetooth, Cmd::ToggleBluetooth, "ctl.bt")];
    for (i, (label, on, cmd, id)) in radios.into_iter().enumerate() {
        let r = Rect::new(area.x + i as f32 * (half + GAP), y, half, ROW_H);
        let (text, style) = match on {
            Some(true) => (format!("{label} · On"), PillStyle::Primary(accent)),
            Some(false) => (format!("{label} · Off"), PillStyle::Utility),
            None => (format!("{label} · n/a"), PillStyle::Utility),
        };
        let icon = (label == "Bluetooth").then_some(Icon::Bluetooth);
        if ui.pill(wid(id), r, &text, icon, style).clicked && on.is_some() {
            send(cmd);
        }
    }

    // ---- Output devices.
    let y = y + ROW_H + GAP;
    ui.c.text("Output", Rect::new(area.x + 2.0, y, area.w, LABEL_H), &TextStyle::footnote().color(palette::TEXT_DIM));
    let mut y = y + LABEL_H;
    if st.control.devices.is_empty() {
        ui.c.text("Looking for sound devices…", Rect::new(area.x + 2.0, y, area.w, DEVICE_H), &TextStyle::footnote().color(palette::TEXT_FAINT));
        return;
    }
    for (i, d) in st.control.devices.iter().take(MAX_DEVICES).enumerate() {
        let r = Rect::new(area.x, y, area.w, DEVICE_H);
        let resp = ui.button(wid_n("ctl.dev", i as u64), r);
        if resp.hovered || d.current {
            ui.c.fill_rrect(r, 8.0, palette::SURFACE_HOVER);
        }
        let ink = if d.current { accent } else { palette::TEXT };
        ui.c.icon(if d.current { Icon::Headphones } else { Icon::Volume }, Rect::new(r.x + 10.0, r.center().y - 8.0, 16.0, 16.0), ink);
        ui.c.text(&d.name, Rect::new(r.x + 34.0, r.y, r.w - 44.0, r.h), &TextStyle::footnote().weight(Weight::Semibold).color(ink));
        if resp.clicked && !d.current {
            send(Cmd::SetDevice(d.id.clone()));
        }
        y += DEVICE_H;
    }
}
