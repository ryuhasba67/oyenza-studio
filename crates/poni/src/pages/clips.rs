//! Listen only while the tab is open. Only explicit pins survive closing it.
mod pins;

use crate::commands::Command;
use crate::events::{AppEvent, EventSink};
use crate::gfx::{Image, TextStyle};
use crate::icons::Icon;
use crate::services::{http::MtaGuard, secret};
use crate::state::AppState;
use crate::ui::{wid, wid_n, Ui};
use pins::Content;
use poni_core::geom::{palette, Rect};
use std::path::PathBuf;
use windows::Foundation::{EventHandler, EventRegistrationToken};
use windows::ApplicationModel::DataTransfer::{
    Clipboard, ClipboardContentOptions, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus,
    DataPackage, SetHistoryItemAsContentStatus,
};

const HISTORY_OFF: &str = "Open Windows Settings to enable clipboard history";
const UNAVAILABLE: &str = "Clipboard unavailable. Open Windows clipboard settings";

pub struct Watch {
    hwnd: windows::Win32::Foundation::HWND,
    history: Option<EventRegistrationToken>,
    enabled: Option<EventRegistrationToken>,
    content: Option<EventRegistrationToken>,
}

impl Watch {
    pub fn new(hwnd: windows::Win32::Foundation::HWND, sink: EventSink) -> Self {
        // WM_CLIPBOARDUPDATE also works while another window owns focus.
        let _ = unsafe { windows::Win32::System::DataExchange::AddClipboardFormatListener(hwnd) };
        let notify = |sink: EventSink| move || sink.send(AppEvent::ClipboardChanged);
        let change = notify(sink.clone());
        let history = Clipboard::HistoryChanged(&EventHandler::new(move |_, _| { change(); Ok(()) })).ok();
        let change = notify(sink.clone());
        let enabled = Clipboard::HistoryEnabledChanged(&EventHandler::new(move |_, _| { change(); Ok(()) })).ok();
        // ContentChanged may precede the history commit. Prefer HistoryChanged
        // so a copy never replaces the list with a pre-commit snapshot.
        let content = if history.is_none() {
            Clipboard::ContentChanged(&EventHandler::new(move |_, _| { sink.send(AppEvent::ClipboardChanged); Ok(()) })).ok()
        } else { None };
        Self { hwnd, history, enabled, content }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::System::DataExchange::RemoveClipboardFormatListener(self.hwnd) };
        if let Some(token) = self.history.take() { let _ = Clipboard::RemoveHistoryChanged(token); }
        if let Some(token) = self.enabled.take() { let _ = Clipboard::RemoveHistoryEnabledChanged(token); }
        if let Some(token) = self.content.take() { let _ = Clipboard::RemoveContentChanged(token); }
    }
}

#[derive(Clone, Debug)]
enum Source {
    Windows(ClipboardHistoryItem),
    Pin(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Clip {
    source: Source,
    key: [u8; 32],
    text: String,
    image: Option<Image>,
}

impl Clip {
    fn new(source: Source, content: Content) -> Self {
        let image = if content.bitmap.is_empty() { None } else {
            crate::services::imaging::decode_bytes(&content.bitmap, 96).ok()
        };
        Self { source, key: content.key(), text: content.text.chars().take(4096).collect(), image }
    }

    fn pinned(&self) -> bool {
        matches!(self.source, Source::Pin(_))
    }

    fn toggle(&self) -> bool {
        match &self.source {
            Source::Pin(path) => secret::delete(path).is_ok(),
            Source::Windows(item) => Content::read(item)
                .filter(|data| data.key() == self.key)
                .is_some_and(|data| pins::save(&pins::dir(), &data).is_ok()),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct History {
    generation: u64,
    pub loaded: bool,
    items: Vec<Clip>,
    status: &'static str,
    error: &'static str,
    saving: bool,
    pasting: bool,
    reading: bool,
    dirty: bool,
    query: String,
    scroll: f32,
    motion: super::ScrollMotion,
    focus: bool,
}

fn worker(name: &str, job: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name(name.into()).spawn(move || {
        let _com = MtaGuard::new();
        job();
    }).is_ok()
}

impl History {
    pub fn close(&mut self) {
        if self.loaded {
            *self = Self {
                generation: self.generation.wrapping_add(1),
                // An immediate reopen must wait for the outstanding disk change.
                saving: self.saving,
                ..Default::default()
            };
        }
    }

    pub fn load(&mut self, sink: EventSink) {
        self.focus = !self.loaded;
        self.loaded = true;
        if self.saving {
            self.status = "Updating pins…";
            return;
        }
        self.status = "Reading clipboard…";
        self.reading = true;
        self.dirty = false;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let previous = self.items.clone();
        if !worker("poni-win-v", move || {
            let (mut clips, failed) = read_pins(&pins::dir());
            let status = read_windows(&mut clips, previous).unwrap_or(UNAVAILABLE);
            sink.send(AppEvent::Clips(generation, clips, status, failed));
        }) {
            self.reading = false;
            self.status = "Unable to read the clipboard";
        }
    }

    pub fn changed(&mut self) {
        self.dirty = self.loaded;
    }

    pub fn refresh_if_needed(&mut self, sink: &EventSink) {
        if self.loaded && self.dirty && !self.reading && !self.saving && !self.pasting {
            self.load(sink.clone());
        }
    }

    pub fn append(&mut self, generation: u64, items: Vec<Clip>, status: &'static str, failed: bool) -> bool {
        if !self.loaded || generation != self.generation { return false; }
        self.reading = false;
        if self.saving || self.pasting { self.dirty = true; }
        if self.dirty { return false; }
        self.status = status;
        if failed { self.error = "Some saved pins could not be read"; }
        let mut fresh = Vec::<Clip>::with_capacity(items.len());
        for clip in items {
            if !fresh.iter().any(|c| c.key == clip.key) {
                fresh.push(clip);
            }
        }
        if self.items.iter().map(|c| c.key).ne(fresh.iter().map(|c| c.key)) {
            self.scroll = 0.0;
            self.motion = Default::default();
        }
        self.items = fresh;
        true
    }

    pub fn toggle(&mut self, index: usize, sink: EventSink) {
        if self.saving || self.pasting { return; }
        let Some(clip) = self.items.get(index).cloned() else { return };
        self.error = "";
        self.saving = worker("poni-clip-pin", move || sink.send(AppEvent::ClipPinChanged(clip.toggle())));
        if !self.saving { self.error = "Could not update pin"; }
    }

    pub fn saved(&mut self, ok: bool, sink: EventSink) {
        self.saving = false;
        if !self.loaded { return; }
        if !ok { self.error = "Could not update pin. Try again."; }
        if ok || self.items.is_empty() || self.dirty {
            self.scroll = 0.0;
            self.motion = Default::default();
            self.load(sink);
        }
    }

    // Prepare images off the UI thread. Check the generation again before
    // changing the global clipboard or sending Ctrl+V.
    pub fn paste(&mut self, index: usize, sink: EventSink) -> bool {
        if self.saving || self.pasting { return false; }
        let Some(clip) = self.items.get(index) else { return false };
        match &clip.source {
            Source::Windows(item) => {
                if Clipboard::SetHistoryItemAsContent(item).ok() == Some(SetHistoryItemAsContentStatus::Success) {
                    return true;
                }
                self.error = "Clipboard item is no longer available";
            }
            Source::Pin(path) => {
                let (path, key, generation) = (path.clone(), clip.key, self.generation);
                self.pasting = worker("poni-clip-paste", move || {
                    let data = pins::load(&path).filter(|c| c.key() == key).and_then(|c| c.package().ok());
                    sink.send(AppEvent::ClipPaste(generation, data));
                });
                if !self.pasting { self.error = "Could not paste pin"; }
            }
        }
        false
    }

    pub fn finish_paste(&mut self, generation: u64, data: Option<DataPackage>) -> bool {
        if generation != self.generation || !self.pasting { return false; }
        self.pasting = false;
        if data.is_some_and(|data| put_pin(&data).unwrap_or(false)) { return true; }
        self.error = "Could not paste pin";
        false
    }
}

fn put_pin(data: &DataPackage) -> windows::core::Result<bool> {
    let options = ClipboardContentOptions::new()?;
    options.SetIsRoamable(false)?;
    options.SetIsAllowedInHistory(false)?;
    Clipboard::SetContentWithOptions(data, &options)
}

fn read_pins(root: &std::path::Path) -> (Vec<Clip>, bool) {
    let mut clips = Vec::new();
    let Ok(paths) = pins::paths(root) else { return (clips, true) };
    let mut failed = false;
    for path in paths {
        if let Some(data) = pins::load(&path) {
            clips.push(Clip::new(Source::Pin(path), data));
        } else {
            failed = true;
        }
    }
    (clips, failed)
}

fn read_windows(clips: &mut Vec<Clip>, previous: Vec<Clip>) -> windows::core::Result<&'static str> {
    let result = crate::services::media::clipboard_result(&Clipboard::GetHistoryItemsAsync()?)?;
    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(HISTORY_OFF);
    }
    // Reuse decoded previews by immutable Windows history id. Copying a
    // short text should not decode every screenshot in the list again.
    let mut known: std::collections::HashMap<_, _> = previous.into_iter().filter_map(|clip| {
        let Source::Windows(old) = &clip.source else { return None };
        let id = old.Id().ok()?;
        (!id.is_empty()).then_some((id, clip))
    }).collect();
    for item in result.Items()?.into_iter().take(25) {
        if let Some(mut clip) = item.Id().ok().and_then(|id| known.remove(&id)) {
            clip.source = Source::Windows(item);
            clips.push(clip);
        } else if let Some(data) = Content::read(&item) {
            clips.push(Clip::new(Source::Windows(item), data));
        }
    }
    Ok("No recent text or pictures")
}

#[test]
fn saved_rows_survive_disabled_history_and_ignore_late_replies() {
    let mut h = History { loaded: true, ..Default::default() };
    let pin = Clip::new(Source::Pin("example.pin".into()), Content {
        text: "a".repeat(4097), bitmap: vec![],
    });
    let generation = h.generation;
    assert!(h.append(generation, vec![pin.clone()], HISTORY_OFF, false));
    assert_eq!(h.items[0].text.len(), 4096);
    assert_ne!(h.items[0].key, Content { text: h.items[0].text.clone(), bitmap: vec![] }.key());
    h.saving = true;
    h.close();
    assert!(h.items.is_empty() && h.saving);
    h.loaded = true;
    assert!(!h.append(generation, vec![pin], "stale", true));
    assert!(h.items.is_empty() && h.error.is_empty());
}

#[test]
fn live_copy_keeps_search_replaces_rows_and_coalesces_stale_reads() {
    let mut h = History { loaded: true, query: "note".into(), ..Default::default() };
    let clip = |s: &str| Clip::new(Source::Pin("saved.pin".into()), Content { text: s.into(), bitmap: vec![] });
    assert!(h.append(0, vec![clip("old")], "", false));
    h.reading = true;
    h.changed();
    h.changed();
    assert!(!h.append(0, vec![clip("stale")], "", false));
    assert!(h.dirty && !h.reading);
    assert_eq!(h.items[0].text, "old");
    h.dirty = false;
    assert!(h.append(0, vec![clip("note"), clip("note")], "", false));
    assert_eq!(h.items.len(), 1);
    assert_eq!(h.items[0].text, "note");
    assert_eq!(h.query, "note");
    assert!(h.append(0, vec![], HISTORY_OFF, false));
    assert!(h.items.is_empty());
}

#[test]
fn leaving_history_invalidates_pending_results_and_clears_search() {
    let mut h = History {
        loaded: true,
        pasting: true,
        query: "test".into(),
        ..Default::default()
    };
    let request = h.generation;
    h.close();
    assert_ne!(request, h.generation);
    assert!(h.query.is_empty() && !h.loaded);
    h.loaded = true;
    h.pasting = true;
    assert!(!h.finish_paste(request, None));
    assert!(h.pasting);
    assert!(h.error.is_empty());
}

#[test]
#[ignore = "uses the Windows software renderer"]
fn clipboard_pin_targets_and_filtered_paste() {
    use crate::ui::{Hit, Input, KeyInput, MouseButton};
    use windows::Win32::Foundation::{HWND, RECT};
    for dpi in [96, 120, 144, 192] {
        let mut gfx = crate::gfx::Gfx::new(dpi as f32, HWND::default()).unwrap().software_only();
        let (w, h) = (480 * dpi / 96, 216 * dpi / 96);
        gfx.set_surface(w, h).unwrap();
        let bounds = RECT { left: 0, top: 0, right: w, bottom: h };
        let mut st = AppState::new(Default::default(), Default::default());
        st.ui.clips.focus = true;
        for label in ["First", "Ghim văn bản", "Last"] {
            st.ui.clips.items.push(Clip::new(Source::Pin(label.into()), Content {
                text: label.into(), bitmap: Vec::new(),
            }));
        }
        let mut input = Input::default();
        let mut hits = Vec::<Hit>::new();
        let key = u64::from_le_bytes(st.ui.clips.items[1].key[..8].try_into().unwrap());
        let pin = wid_n("clips.pin", key);
        for frame in 0..4 {
            match frame {
                1 => input.keys.push(KeyInput::Char('g')),
                2 => {
                    let point = hits.iter().find(|h| h.id == pin).unwrap().rect.center();
                    assert_eq!(hits.iter().rev().find(|h| h.rect.contains(point)).unwrap().id, pin);
                    input.mouse = Some(point);
                    input.clicked = Some((pin, MouseButton::Left));
                }
                3 => input.keys.push(KeyInput::Enter),
                _ => {}
            }
            hits.clear();
            gfx.request_capture(bounds);
            let mut canvas = gfx.begin(bounds).unwrap();
            canvas.fill_rect(Rect::new(0.0, 0.0, 480.0, 216.0), palette::SURFACE);
            let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, frame as f64);
            draw(&mut ui, &mut st, Rect::new(8.0, 8.0, 464.0, 200.0));
            gfx.end().unwrap();
            let mut pixels = gfx.take_capture();
            if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
                for p in pixels.chunks_exact_mut(4) { p.swap(0, 2); }
                crate::png::save_rgba(PathBuf::from(dir).join(format!("clipboard-{dpi}-{frame}.png")), w as u32, h as u32, &pixels).unwrap();
            }
            if frame == 1 { assert_eq!(st.ui.clips.query, "g"); }
            if frame == 2 { assert_eq!(st.cmds, [Command::ToggleClipPin(1)]); }
            if frame == 3 { assert_eq!(st.cmds, [Command::PasteHistory(1)]); }
            st.cmds.clear();
            input.end_frame();
        }
    }
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let h = &mut st.ui.clips;
    let id = wid("clips.search");
    if h.focus {
        h.focus = false;
        ui.focus_input(id, &h.query);
    }
    let field = Rect::new(area.x, area.y, area.w, 34.0);
    let edit = ui.text_input_row(
        id,
        field,
        &mut h.query,
        "Search clipboard history · Win + V",
        100,
        st.accent,
        Some(Icon::Search),
    );
    if edit.changed {
        h.scroll = 0.0;
        h.motion = Default::default();
    }
    let q = h.query.trim().to_lowercase();
    let message = if h.saving && !h.items.is_empty() { "Updating pins…" } else if h.pasting { "Preparing paste…" } else { h.error };
    let top = if message.is_empty() { 42.0 } else {
        ui.c.text(message, Rect::new(area.x, area.y + 36.0, area.w, 20.0), &TextStyle::footnote().center());
        60.0
    };
    let list = Rect::new(area.x, area.y + top, area.w, area.h - top);
    let hits: Vec<_> = h
        .items
        .iter()
        .enumerate()
        .filter(|(_, e)| q.is_empty() || e.text.to_lowercase().contains(&q) || (e.image.is_some() && "image picture screenshot".contains(&q)))
        .collect();
    if hits.is_empty() {
        let label = if h.items.is_empty() { h.status } else { "No matching items" };
        ui.c.text(label, list, &TextStyle::footnote().center().color(palette::TEXT_DIM));
        if h.items.is_empty() && matches!(h.status, HISTORY_OFF | UNAVAILABLE) && ui.button(wid("clips.settings"), list).clicked {
            let _ = std::process::Command::new("explorer.exe").arg("ms-settings:clipboard").spawn();
        }
        return;
    }
    const ROW: f32 = 51.0;
    let max = (hits.len() as f32 * ROW - list.h).max(0.0);
    h.scroll = (h.scroll - ui.wheel_in(list) * ROW).clamp(0.0, max);
    let scroll = h.motion.offset(ui, h.scroll, max, false);
    let mut chosen = None;
    ui.c.clip(list);
    for (i, &(index, clip)) in hits.iter().enumerate() {
        let r = Rect::new(list.x, list.y + i as f32 * ROW - scroll, list.w - 6.0, ROW - 3.0);
        if r.bottom() <= list.y || r.y >= list.bottom() {
            continue;
        }
        let key = u64::from_le_bytes(clip.key[..8].try_into().unwrap());
        let y = r.y.max(list.y);
        let visible = Rect::new(r.x, y, r.w, r.bottom().min(list.bottom()) - y);
        let (resp, fx) = ui.action(wid_n("clips.row", key), visible);
        ui.c.fill_rrect(fx.surface(r), 9.0, fx.tint(palette::SURFACE, palette::SURFACE_HOVER, palette::SURFACE_PRESSED));
        if let Some(img) = &clip.image {
            let k = 40.0 / img.width.max(img.height).max(1) as f32;
            ui.c.image(
                img,
                Rect::from_center(
                    poni_core::geom::Point::new(r.x + 27.0, r.center().y),
                    img.width as f32 * k,
                    img.height as f32 * k,
                ),
                4.0,
            );
        } else {
            ui.c.icon(Icon::Clipboard, Rect::new(r.x + 16.0, r.y + 13.0, 22.0, 22.0), st.accent);
        }
        let label = if clip.text.is_empty() {
            "Image".into()
        } else {
            clip.text.lines().take(2).collect::<Vec<_>>().join("  ")
        };
        ui.c.text(&label, Rect::new(r.x + 55.0, r.y, r.w - 139.0, r.h), &TextStyle::footnote());
        let paste = Rect::new(r.right() - 40.0, r.center().y - 16.0, 32.0, 32.0);
        ui.c.icon(Icon::Paste, fx.icon(paste.inset(6.0, 6.0)), st.accent);
        let pin = Rect::new(paste.x - 36.0, paste.y, 32.0, 32.0);
        let (icon, color, tip) = if clip.pinned() {
            (Icon::PinFill, st.accent, "Unpin")
        } else {
            (Icon::Pin, palette::TEXT_DIM, "Pin to keep after restart")
        };
        // The app hit-tests in reverse order. Never register a scrolled-out
        // pin above the list where it would steal clicks from the search bar.
        let pin_y = pin.y.max(list.y);
        let pin_hit = Rect::new(pin.x, pin_y, pin.w, (pin.bottom().min(list.bottom()) - pin_y).max(0.0));
        let (pin_resp, pin_fx) = ui.action(wid_n("clips.pin", key), pin_hit);
        ui.c.icon(icon, pin_fx.icon(pin.inset(7.0, 7.0)), color);
        if pin_resp.hovered && ui.hovered(list) {
            super::action_tip(ui, pin, tip);
        } else if ui.hovered(list) && ui.hovered(paste) {
            super::action_tip(ui, paste, "Paste");
        }
        if pin_resp.clicked && ui.hovered(list) {
            chosen = Some(Command::ToggleClipPin(index));
        } else if resp.clicked && ui.hovered(list) && !pin_resp.hovered {
            chosen = Some(Command::PasteHistory(index));
        }
    }
    if max > 0.0 {
        let k = list.h / (list.h + max);
        ui.c.fill_rrect(
            Rect::new(list.right() - 3.0, list.y + scroll * k, 2.0, list.h * k),
            1.0,
            palette::TEXT_FAINT,
        );
    }
    ui.c.unclip();
    if edit.submitted && !edit.cancelled && chosen.is_none() {
        chosen = Some(Command::PasteHistory(hits[0].0));
    }
    if let Some(command) = chosen {
        st.cmd(command);
    }
}
