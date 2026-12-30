//! Read the Windows history on demand. No clipboard watcher or local history file.
use crate::events::{AppEvent, EventSink};
use crate::gfx::{Image, TextStyle};
use crate::icons::Icon;
use crate::state::AppState;
use crate::ui::{wid, wid_n, Ui};
use poni_core::geom::{palette, Rect};
use windows::core::Interface;
use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus, StandardDataFormats};

#[derive(Clone, Debug)]
pub struct Clip {
    item: ClipboardHistoryItem,
    text: String,
    image: Option<Image>,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    pub generation: u64,
    pub loaded: bool,
    pub items: Vec<Clip>,
    pub status: &'static str,
    query: String,
    scroll: f32,
    motion: super::ScrollMotion,
    focus: bool,
}

impl History {
    pub fn close(&mut self) {
        if self.loaded {
            *self = Self {
                generation: self.generation.wrapping_add(1),
                ..Default::default()
            };
        }
    }

    pub fn load(&mut self, sink: EventSink) {
        self.loaded = true;
        self.focus = true;
        self.status = "Reading Windows clipboard history…";
        let generation = self.generation;
        if std::thread::Builder::new()
            .name("poni-win-v".into())
            .spawn(move || {
                let _com = crate::services::http::MtaGuard::new();
                let (clips, status) = read().unwrap_or((Vec::new(), "Clipboard unavailable. Open Windows clipboard settings"));
                sink.send(AppEvent::Clips(generation, clips, status));
            })
            .is_err()
        {
            self.status = "Unable to read the clipboard";
        }
    }
}

#[test]
fn leaving_history_invalidates_pending_results_and_clears_search() {
    let mut h = History {
        loaded: true,
        query: "test".into(),
        ..Default::default()
    };
    let request = h.generation;
    h.close();
    assert_ne!(request, h.generation);
    assert!(h.query.is_empty() && !h.loaded);
}

fn read() -> windows::core::Result<(Vec<Clip>, &'static str)> {
    let mut clips = Vec::new();
    let result = Clipboard::GetHistoryItemsAsync()?.get()?;
    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok((clips, "Open Windows Settings to enable clipboard history"));
    }
    let text = StandardDataFormats::Text()?;
    let bitmap = StandardDataFormats::Bitmap()?;
    for item in result.Items()?.into_iter().take(25) {
        let Ok(data) = item.Content() else { continue };
        let preview = if data.Contains(&text).unwrap_or(false) {
            data.GetTextAsync()
                .and_then(|op| op.get())
                .map(|s| s.to_string().chars().take(4096).collect::<String>())
                .unwrap_or_default()
        } else {
            String::new()
        };
        let image = if data.Contains(&bitmap).unwrap_or(false) {
            data.GetBitmapAsync()
                .and_then(|op| op.get())
                .ok()
                .and_then(|r| crate::services::media::preview_bitmap(&r.cast().ok()?))
        } else {
            None
        };
        if !preview.is_empty() || image.is_some() {
            clips.push(Clip {
                item,
                text: preview,
                image,
            });
        }
    }
    Ok((clips, "No recent text or pictures"))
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
    let list = Rect::new(area.x, area.y + 42.0, area.w, area.h - 42.0);
    let hits: Vec<_> = h
        .items
        .iter()
        .filter(|e| q.is_empty() || e.text.to_lowercase().contains(&q) || (e.image.is_some() && "image picture screenshot".contains(&q)))
        .collect();
    if hits.is_empty() {
        let label = if h.items.is_empty() { h.status } else { "No matching items" };
        ui.c.text(label, list, &TextStyle::footnote().center().color(palette::TEXT_DIM));
        if h.items.is_empty() && ui.button(wid("clips.settings"), list).clicked {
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
    for (i, clip) in hits.iter().enumerate() {
        let r = Rect::new(list.x, list.y + i as f32 * ROW - scroll, list.w - 6.0, ROW - 3.0);
        if r.bottom() <= list.y || r.y >= list.bottom() {
            continue;
        }
        let (resp, fx) = ui.action(wid_n("clips.row", i as u64), r);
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
        ui.c.text(&label, Rect::new(r.x + 55.0, r.y, r.w - 103.0, r.h), &TextStyle::footnote());
        let paste = Rect::new(r.right() - 40.0, r.center().y - 16.0, 32.0, 32.0);
        ui.c.icon(Icon::Paste, fx.icon(paste.inset(6.0, 6.0)), st.accent);
        if ui.hovered(list) && ui.hovered(paste) {
            super::action_tip(ui, paste, "Paste");
        }
        if resp.clicked && ui.hovered(list) {
            chosen = Some(clip.item.clone());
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
    if edit.submitted {
        chosen = Some(hits[0].item.clone());
    }
    if let Some(item) = chosen {
        st.cmd(crate::commands::Command::PasteHistory(item));
    }
}
