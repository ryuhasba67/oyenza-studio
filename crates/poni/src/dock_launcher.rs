use super::super::dock_start::{Layout, Tile};
use super::*;
use poni_core::geom::Point;
use poni_core::settings::{StartIcon, StartSlot};
use std::sync::Arc;
#[path = "dock_start_drag.rs"]
mod drag;
pub(super) const FOOTER: f32 = 72.0;
const POWER: [(&str, Icon, &str); 5] = [
    ("Sign out", Icon::Lock, "/l"),
    ("Sleep", Icon::Moon, "sleep"),
    ("Hibernate", Icon::Disk, "/h"),
    ("Shut down", Icon::Stop, "/s"),
    ("Restart", Icon::Reset, "/r"),
];

pub(super) struct Start {
    layout: Option<Arc<Layout>>,
    refresh_pending: bool,
    all: bool,
    query: String,
    // Keep the outgoing page only until the horizontal transition lands.
    outgoing: Option<(Vec<Row>, f32)>,
    progress: f32,
    added: Vec<String>,
    slots: Vec<StartSlot>,
    drag: Option<drag::Drag>,
    cancelled_drag: bool,
    hidden: Vec<String>,
    has_pins: bool,
    folder: Option<Folder>,
    recommended: Option<f32>,
}

const FOLDER_ICONS: &[(StartIcon, Icon)] = &[
    (StartIcon::Apps, Icon::App), (StartIcon::Folder, Icon::Folder), (StartIcon::Music, Icon::Music),
    (StartIcon::Gamepad, Icon::Gamepad), (StartIcon::Camera, Icon::Camera),
    (StartIcon::Bolt, Icon::Bolt), (StartIcon::Gear, Icon::Gear),
];

fn icon_index(icon: StartIcon) -> usize {
    FOLDER_ICONS.iter().position(|(id, _)| *id == icon).unwrap_or(0)
}

struct FolderEdit {
    name: String,
    icon: usize,
}

struct Folder {
    edit: Option<FolderEdit>,
    icon: StartIcon,
    name: String,
    anchor: Point,
    progress: f32,
    closing: bool,
    behind: Vec<Row>,
    origin: usize,
    bounds: Rect,
    view: Rect,
    offset: f32,
    limit: f32,
}

impl Folder {
    fn visibility(&self) -> f32 {
        self.progress * self.progress * (3.0 - 2.0 * self.progress)
    }
    fn scale(&self) -> f32 {
        0.84 + 0.16 * self.visibility()
    }
    // Invert the same transform used to paint the card, even mid-transition.
    fn local(&self, p: Point) -> Point {
        let a = self.anchor;
        Point::new(a.x + (p.x - a.x) / self.scale(), a.y + (p.y - a.y) / self.scale())
    }
}

impl Menu {
    pub(crate) fn in_folder(&self) -> bool {
        self.start.as_ref().is_some_and(|s| s.folder.is_some())
    }
    fn open_folder(&mut self, i: usize, tile: Tile) {
        let b = self.bounds;
        let cols = (((b.w - 58.0) / 90.0) as usize).clamp(1, 4).min(tile.children.len().clamp(3, 4));
        let w = (cols as f32 * 96.0 + 32.0).min(b.w - 28.0);
        let height = tile.children.len().div_ceil(cols) as f32 * 82.0;
        let h = (height + 78.0).min(b.h - 28.0);
        let card = Rect::from_center(b.center(), w, h);
        let view = Rect::new(card.x + 16.0, card.y + 60.0, w - 32.0, h - 78.0);
        let cw = view.w / cols as f32;
        let mut rows = vec![Row {
            rect: Rect::new(card.right() - 47.0, card.y + 12.0, 32.0, 32.0),
            icon: Icon::Close,
            label: "Close".into(),
            choice: Choice::Back,
            divider: false,
        }, Row {
            rect: Rect::new(card.right() - 109.0, card.y + 12.0, 56.0, 32.0),
            ..Row::option("Edit", Icon::Gear, Choice::EditFolder)
        }, Row {
            rect: Rect::new(card.x + 14.0, card.y + 12.0, 40.0, 32.0),
            ..Row::option("Change icon", Icon::App, Choice::FolderIcon)
        }];
        for (n, t) in tile.children.into_iter().enumerate() {
            rows.push(Row::tile(
                t,
                Rect::new(view.x + (n % cols) as f32 * cw, view.y + (n / cols) as f32 * 82.0, cw, 82.0),
                false,
            ));
        }
        let mut anchor = self.rows[i].rect.center();
        anchor.y -= self.scroll;
        self.start.as_mut().unwrap().folder = Some(Folder {
            edit: None,
            icon: tile.folder_icon,
            name: tile.label,
            anchor,
            progress: 0.0,
            closing: false,
            behind: std::mem::replace(&mut self.rows, rows),
            origin: i,
            bounds: card,
            view,
            offset: 0.0,
            limit: (height - view.h).max(0.0),
        });
        self.from = None;
        self.selected = None;
        self.heat = 1.0;
        let _ = self.paint();
    }
    pub fn dismiss_folder(&mut self) -> bool {
        let Some(folder) = self.start.as_mut().and_then(|s| s.folder.as_mut()) else {
            return false;
        };
        folder.closing = true;
        self.scroll_to = None;
        true
    }
    pub(crate) fn folder_closing(&self) -> bool {
        self.start.as_ref().and_then(|s| s.folder.as_ref()).is_some_and(|f| f.closing)
    }
    pub(super) fn advance_start(&mut self, dt: f32) {
        let Some(s) = self.start.as_mut() else { return };
        if let Some(d) = s.drag.as_mut() { d.dirty = false; }
        s.progress = (s.progress + dt / 0.235).min(1.0);
        if s.progress >= 1.0 { s.outgoing = None; }
        let Some(f) = &mut s.folder else { return };
        if !f.closing {
            f.progress = (f.progress + dt / 0.19).min(1.0);
        } else {
            f.progress -= dt / 0.145;
            if f.progress <= 0.0 {
                let folder = s.folder.take().unwrap();
                self.rows = folder.behind;
                self.selected = Some(folder.origin);
                self.from = None;
                self.heat = 1.0;
                self.resume_start_refresh();
            }
        }
    }
    pub(super) fn folder_hit(&self, p: poni_core::geom::Point) -> Option<usize> {
        let folder = self.start.as_ref()?.folder.as_ref()?;
        if folder.closing || folder.progress == 0.0 { return None; }
        let p = folder.local(p);
        self.rows
            .iter()
            .position(|row| (!matches!(row.choice, Choice::Tile(_)) || folder.view.contains(p)) && row.rect.contains(p))
    }
    fn scroll_folder(&mut self, delta: f32) {
        let Some(f) = self.start.as_mut().and_then(|s| s.folder.as_mut()) else {
            return;
        };
        let next = (f.offset + delta).clamp(0.0, f.limit);
        if next != f.offset {
            for row in self.rows.iter_mut().filter(|r| matches!(r.choice, Choice::Tile(_))) {
                row.rect.y += f.offset - next;
            }
            f.offset = next;
        }
    }
    pub(in crate::dock_host) fn start(d: &DockWindow, index: usize) -> Result<Self> {
        let start = Start {
            layout: dock_start::snapshot(),
            refresh_pending: false,
            all: false,
            query: String::new(),
            outgoing: None,
            progress: 1.0,
            added: d.options.added_start_pins.clone(),
            slots: d.options.start_slots.clone(),
            drag: None,
            cancelled_drag: false,
            hidden: d.options.hidden_start_pins.clone(),
            has_pins: false,
            folder: None,
            recommended: None,
        };
        Self::create(d, Some(index), 552.0, 626.0, vec![], None, Some(start), None)
    }
    pub fn is_start(&self) -> bool {
        self.start.is_some()
    }
    pub(in crate::dock_host) fn start_layout(&self) -> Option<Arc<Layout>> {
        self.start.as_ref()?.layout.clone()
    }
    pub fn loaded(&mut self) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON, VK_RBUTTON};
        if !self.is_start() { return; }
        let pressed = [VK_LBUTTON, VK_RBUTTON].iter().any(|key| unsafe { GetKeyState(key.0 as i32) } < 0);
        self.refresh_start(pressed);
    }
    pub(crate) fn resume_start_refresh(&mut self) {
        if self.start.as_ref().is_some_and(|s| s.refresh_pending) { self.loaded(); }
    }
    pub(in crate::dock_host) fn refresh_start(&mut self, pressed: bool) {
        let Some(s) = &mut self.start else { return };
        s.refresh_pending = pressed || s.drag.is_some() || s.folder.is_some() || self.popup.is_some() || self.child.is_some();
        if s.refresh_pending || self.closing {
            return;
        }
        let Some(latest) = dock_start::snapshot() else { return };
        if s.layout.as_ref().is_some_and(|old| Arc::ptr_eq(old, &latest)
            || (Tile::same_pins(&old.pinned, &latest.pinned) && Tile::same_pins(&old.recent, &latest.recent)
                && Tile::same_pins(&old.local, &latest.local))) {
            return;
        }
        // The cache may predate an Explorer pin. Update this open menu as soon
        // as the shell replies, without disturbing a search or an active press.
        s.layout = Some(latest);
        if s.all { return; }
        self.rebuild();
        let _ = self.fit().and_then(|_| self.paint());
    }
    pub(super) fn all_apps(&self) -> bool {
        self.start.as_ref().is_some_and(|s| s.all) && self.popup.is_none()
    }

    pub fn apps_ready(&mut self) {
        if !self.all_apps() { return; }
        let target = self.selected.and_then(|i| match &self.rows.get(i)?.choice {
            Choice::Tile(tile) => Some(tile.path.clone()),
            _ => None,
        });
        self.rebuild();
        self.add_footer();
        if let Some(path) = target {
            if let Some(i) = self.rows.iter().position(|row| matches!(&row.choice, Choice::Tile(t) if t.path == path)) {
                self.focus_row(i);
                return;
            }
        }
        let _ = self.paint();
    }

    pub(crate) fn editing_folder(&self) -> bool {
        self.start.as_ref().and_then(|s| s.folder.as_ref()).is_some_and(|f| f.edit.is_some())
    }

    pub(crate) fn edit_folder(&mut self, cycle: i32) {
        let Some(f) = self.start.as_mut().and_then(|s| s.folder.as_mut()) else { return };
        let edit = f.edit.get_or_insert_with(|| FolderEdit { name: String::new(), icon: icon_index(f.icon) });
        edit.icon = (edit.icon as i32 + cycle).rem_euclid(FOLDER_ICONS.len() as i32) as usize;
        let _ = self.paint();
    }

    pub(crate) fn finish_folder_edit(&mut self, save: bool) -> Option<Vec<StartSlot>> {
        let f = self.start.as_mut()?.folder.as_mut()?;
        let edit = f.edit.take()?;
        if !save {
            let _ = self.paint();
            return None;
        }
        let mut slots = drag::slots(&f.behind);
        let slot = slots.get_mut(drag::slot_at(&f.behind, f.origin))?;
        if !edit.name.trim().is_empty() {
            slot.folder = Some(edit.name.trim().into());
        }
        slot.icon = FOLDER_ICONS[edit.icon].0;
        Some(slots)
    }

    pub(crate) fn folder_action(&mut self) -> Option<Vec<StartSlot>> {
        match self.selected.map(|i| &self.rows[i].choice) {
            Some(Choice::FolderIcon) => self.edit_folder(1),
            Some(Choice::EditFolder) if self.editing_folder() => return self.finish_folder_edit(true),
            Some(Choice::EditFolder) => self.edit_folder(0),
            Some(Choice::Back) => { self.finish_folder_edit(false); }
            _ => {}
        }
        None
    }

    pub(crate) fn folder_control(&self) -> bool {
        self.editing_folder() || self.selected.is_some_and(|i| matches!(self.rows[i].choice, Choice::EditFolder | Choice::FolderIcon))
    }

    pub(crate) fn accepts_start_text(&self) -> bool {
        (self.all_apps() || self.editing_folder()) && self.child.is_none()
    }

    pub(crate) fn paste_start(&mut self, text: &str) {
        if !self.accepts_start_text() { return; }
        if let Some(edit) = self.start.as_mut().and_then(|s| s.folder.as_mut()).and_then(|f| f.edit.as_mut()) {
            edit.name.extend(text.chars().filter(|ch| !ch.is_control()).take(48usize.saturating_sub(edit.name.chars().count())));
            let _ = self.paint();
            return;
        }
        let query = &mut self.start.as_mut().unwrap().query;
        query.extend(text.chars().filter(|ch| !ch.is_control()).take(1024usize.saturating_sub(query.chars().count())));
        self.filter_apps();
    }

    pub fn start_char(&mut self, code: u32) -> bool {
        let Some(start) = self.start.as_mut() else { return false };
        if let Some(edit) = start.folder.as_mut().and_then(|f| f.edit.as_mut()) {
            match char::from_u32(code) {
                Some('\u{8}') => { edit.name.pop(); }
                Some(ch) if !ch.is_control() && edit.name.chars().count() < 48 => edit.name.push(ch),
                _ => return false,
            }
            let _ = self.paint();
            return true;
        }
        if !start.all || self.popup.is_some() || self.child.is_some() { return false; }
        match char::from_u32(code) {
            Some('\u{8}') => { start.query.pop(); }
            Some(ch) if !ch.is_control() && start.query.chars().count() < 1024 => start.query.push(ch),
            _ => return false,
        }
        self.filter_apps();
        true
    }

    fn filter_apps(&mut self) {
        self.scroll = 0.0;
        self.rebuild();
        self.add_footer();
        if self.rows.get(1).is_some_and(|r| matches!(r.choice, Choice::Tile(_))) {
            self.selected = Some(1);
        }
        let _ = self.paint();
    }

    pub fn back_from_apps(&mut self) -> bool {
        if !self.start.as_ref().is_some_and(|s| s.all) { return false; }
        self.switch_apps();
        true
    }

    fn switch_apps(&mut self) {
        let Some(s) = self.start.as_mut() else { return };
        s.all = !s.all;
        if !s.all { s.query.clear(); }
        s.outgoing = Some((std::mem::take(&mut self.rows), self.scroll));
        s.progress = 0.0;
        self.scroll = 0.0;
        self.rebuild();
        self.add_footer();
        let _ = self.paint();
    }

    pub(super) fn rebuild(&mut self) {
        self.scroll_to = None;
        let Some(s) = &mut self.start else { return };
        let w = self.bounds.w;
        self.selected = None;
        self.confirm = false;
        self.from = None;
        self.rows.clear();
        if s.all {
            let mut back = Row::option("Back", Icon::Undo, Choice::Apps);
            back.rect = Rect::new(w - 105.0, 12.0, 86.0, 30.0);
            self.rows.push(back);
            let mut y = 96.0;
            for entry in crate::services::search::apps(&s.query) {
                let t = Tile { folder_icon: Default::default(), label: entry.name, path: entry.target, icon: None, children: Vec::new() };
                self.rows.push(Row::tile(t, Rect::new(18.0, y, w - 36.0, 46.0), true));
                y += 46.0;
            }
            self.content = (y + 12.0 + FOOTER).max(self.bounds.h);
            self.scroll = self.scroll.min(self.content - self.bounds.h);
            return;
        }
        let cols = (((w - 32.0) / 86.0) as usize).clamp(1, 6);
        let cw = (w - 32.0) / cols as f32;
        let mut y = 54.0;
        self.rows.push(Row {
            rect: Rect::new(w - 149.0, 12.0, 132.0, 30.0),
            icon: Icon::App,
            label: "All apps".into(),
            choice: Choice::Apps,
            divider: false,
        });
        if !s.hidden.is_empty() {
            let mut restore = Row::option("Restore pins", Icon::Undo, Choice::RestoreStartPins);
            if w < 370.0 {
                restore.rect = Rect::new(18.0, 48.0, 120.0, 30.0);
                y += 36.0;
            } else {
                restore.rect = Rect::new(w - 275.0, 12.0, 120.0, 30.0);
            }
            self.rows.push(restore);
        }
        s.recommended = None;
        s.has_pins = false;
        if let Some(layout) = &s.layout {
            let mut i = 0;
            for t in layout.arranged(&s.added, &s.hidden, &s.slots) {
                let r = Rect::new(16.0 + (i % cols) as f32 * cw, y + (i / cols) as f32 * 76.0, cw, 76.0);
                self.rows.push(Row::tile(t, r, false));
                i += 1;
            }
            s.has_pins = i != 0;
            y += i.div_ceil(cols).max(1) as f32 * 76.0;
            if !layout.recent.is_empty() {
                s.recommended = Some(y + 10.0);
                y += 52.0;
                let n = if w >= 400.0 { 2 } else { 1 };
                let width = (w - 32.0) / n as f32;
                for (i, t) in layout.recent.iter().cloned().enumerate() {
                    self.rows.push(Row::tile(
                        t,
                        Rect::new(16.0 + (i % n) as f32 * width, y + (i / n) as f32 * 46.0, width, 46.0),
                        true,
                    ));
                }
                y += layout.recent.len().div_ceil(n) as f32 * 46.0;
            }
        }
        self.content = if s.layout.is_none() { self.bounds.h } else { y + 18.0 + FOOTER };
        self.scroll = self.scroll.min((self.content - self.bounds.h).max(0.0));
    }
    pub(super) fn footer_height(&self) -> f32 {
        if self.is_start() {
            FOOTER
        } else {
            0.0
        }
    }
    pub(super) fn add_footer(&mut self) {
        if !self.is_start() {
            return;
        }
        let w = self.bounds.w;
        let y = self.bounds.h - FOOTER + 13.0;
        let step = ((w - 84.0) / 4.0).clamp(28.0, 46.0);
        let x = w - 14.0 - step * 4.0;
        let name = self.start.as_ref().and_then(|s| s.layout.as_ref()).map(|l| l.profile.name.as_str())
            .filter(|s| !s.is_empty()).unwrap_or("Account");
        for (label, icon, choice, left, width) in [
            (name, Icon::Circle, Choice::Account, 14.0, (x - 20.0).max(40.0)),
            ("Windows Start", Icon::Windows, Choice::Native, x, step - 3.0),
            ("Downloads", Icon::Download, Choice::Downloads, x + step, step - 3.0),
            ("Settings", Icon::Gear, Choice::Tool(Tool::Settings("")), x + 2.0 * step, step - 3.0),
            ("Power", Icon::Stop, Choice::Power, x + 3.0 * step, step - 3.0),
        ] {
            self.rows.push(Row {
                label: label.into(),
                icon,
                choice,
                rect: Rect::new(left, y, width, 44.0),
                divider: false,
            });
        }
    }
    fn show_popup(&mut self, origin: usize, mut entries: Vec<Row>) {
        let anchor = self.rows[origin].rect;
        let w = (self.bounds.w - 20.0).min(230.0);
        let step = ((self.bounds.h - 28.0) / entries.len() as f32).min(MENU_ROW_H);
        let h = step * entries.len() as f32 + 12.0;
        let x = (anchor.center().x + 10.0).clamp(10.0, (self.bounds.w - w - 10.0).max(10.0));
        let y = if self.rows[origin].footer() {
            anchor.y - h - 5.0
        } else {
            anchor.center().y - if self.in_folder() { 0.0 } else { self.scroll } - 16.0
        };
        let y = y.clamp(8.0, (self.bounds.h - h - 8.0).max(8.0));
        for (i, r) in entries.iter_mut().enumerate() {
            r.rect = Rect::new(x + 6.0, y + 6.0 + step * i as f32, w - 12.0, step);
        }
        self.popup = Some(Popup {
            behind: std::mem::replace(&mut self.rows, entries),
            rect: Rect::new(x, y, w, h),
            origin,
        });
        self.selected = None;
        self.heat = 1.0;
        self.confirm = false;
        let _ = self.paint();
    }
    pub(super) fn power_popup(&mut self, i: usize) {
        self.show_popup(
            i,
            POWER
                .into_iter()
                .map(|(label, icon, op)| Row::option(label, icon, Choice::Tool(Tool::Power(op))))
                .collect(),
        );
    }
    pub fn dismiss_popup(&mut self) -> bool {
        let Some(p) = self.popup.take() else { return false };
        self.rows = p.behind;
        self.item = None;
        self.confirm = false;
        self.selected = Some(p.origin);
        self.from = None;
        self.heat = 1.0;
        let _ = self.paint();
        true
    }
    pub fn click_outside_popup(&mut self, x: i32, y: i32) -> bool {
        if self.selected.is_some() {
            return false;
        }
        if self.dismiss_popup() {
            return true;
        }
        let p = poni_core::geom::Point::new(x as f32 / self.scale, y as f32 / self.scale);
        if self
            .start
            .as_ref()
            .and_then(|s| s.folder.as_ref())
            .is_some_and(|f| !f.bounds.contains(f.local(p)))
        {
            return self.dismiss_folder();
        }
        false
    }
    pub(super) fn navigate(&mut self, i: usize) -> bool {
        match &self.rows[i].choice {
            Choice::Tile(t) if !t.children.is_empty() => {
                self.open_folder(i, t.clone());
                return true;
            }
            Choice::Apps => { self.switch_apps(); return true; }
            Choice::Back => return self.dismiss_folder(),
            Choice::Tool(Tool::PowerMenu | Tool::MainMenu) => {
                let power = matches!(self.rows[i].choice, Choice::Tool(Tool::PowerMenu));
                self.rows.clear();
                let mut y = 7.0;
                let mut add = |label: &str, icon, choice, divider| {
                    if divider {
                        y += 9.0;
                    }
                    self.rows.push(Row {
                        label: label.into(),
                        icon,
                        choice,
                        divider,
                        rect: Rect::new(6.0, y, self.bounds.w - 12.0, MENU_ROW_H),
                    });
                    y += MENU_ROW_H;
                };
                if power {
                    add("Back", Icon::Undo, Choice::Tool(Tool::MainMenu), false);
                    for (name, icon, op) in POWER {
                        add(name, icon, Choice::Tool(Tool::Power(op)), false);
                    }
                } else {
                    win_x(&mut add);
                }
                self.content = y + 7.0;
                self.selected = None;
                self.confirm = false;
            }
            _ => return false,
        }
        self.scroll = 0.0;
        self.rebuild();
        let _ = self.fit().and_then(|_| self.paint());
        true
    }
    fn scroll_range(&self) -> (f32, f32) {
        if let Some(folder) = self.start.as_ref().and_then(|s| s.folder.as_ref()) {
            (folder.offset, folder.limit)
        } else {
            (self.scroll, (self.content - self.bounds.h).max(0.0))
        }
    }

    pub fn scroll(&mut self, delta: i16) {
        if self.popup.is_some() || self.closing || delta == 0 { return; }
        let (at, limit) = self.scroll_range();
        // Accumulate fast wheel events against the destination, including fractional trackpad steps.
        let next = (self.scroll_to.unwrap_or(at) - delta as f32 * 0.63).clamp(0.0, limit);
        self.scroll_to = (next != at).then_some(next);
        if self.scroll_to.is_some() {
            self.selected = None;
            self.from = None;
            self.heat = 1.0;
            self.confirm = false;
        }
    }

    pub(super) fn advance_scroll(&mut self, dt: f32) {
        let Some(target) = self.scroll_to else { return };
        let (at, limit) = self.scroll_range();
        let target = target.clamp(0.0, limit);
        let (next, moving) = if dt >= 1.0 { (target, false) } else { crate::pages::tasks::glide(at, target, dt * 1.4) };
        if self.in_folder() { self.scroll_folder(next - at); } else { self.scroll = next; }
        self.scroll_to = moving.then_some(target);
    }

    pub(super) fn focus_row(&mut self, i: usize) {
        self.scroll_to = None;
        if self.popup.is_some() || (self.is_start() && self.rows[i].footer()) {
            self.select(Some(i));
            return;
        }
        let r = self.rows[i].rect;
        if let Some(f) = self.start.as_ref().and_then(|s| s.folder.as_ref()) {
            if matches!(self.rows[i].choice, Choice::Tile(_)) {
                let delta = if r.y < f.view.y {
                    r.y - f.view.y
                } else {
                    (r.bottom() - f.view.bottom()).max(0.0)
                };
                self.scroll_folder(delta);
            }
            self.select(Some(i));
            return;
        }
        let h = self.bounds.h - self.footer_height();
        let margin = if self.all_apps() { 94.0 } else { 6.0 };
        if r.y < self.scroll + margin {
            self.scroll = (r.y - margin).max(0.0);
        } else if r.bottom() > self.scroll + h - 6.0 {
            self.scroll = r.bottom() + 6.0 - h;
        }
        self.select(Some(i));
    }
    pub fn vertical_step(&mut self, down: bool) {
        if let Some(i) = self.selected.filter(|_| self.is_start() && self.popup.is_none()) {
            let center = |row: &Row| {
                let mut p = row.rect.center();
                if row.footer() {
                    p.y += (self.content - self.bounds.h).max(0.0);
                }
                p
            };
            let a = center(&self.rows[i]);
            if let Some((j, _)) = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| if down { center(r).y > a.y } else { center(r).y < a.y })
                .min_by_key(|(_, r)| {
                    let b = center(r);
                    ((b.y - a.y).abs() * 1000.0 + (b.x - a.x).abs()) as i32
                })
            {
                self.focus_row(j);
                return;
            }
        }
        self.step(down);
    }
}

impl DockWindow {
    pub(crate) fn sync_start_pins(&mut self, options: &DockOptions) {
        self.options.added_start_pins.clone_from(&options.added_start_pins);
        self.options.start_slots.clone_from(&options.start_slots);
        self.options.hidden_start_pins.clone_from(&options.hidden_start_pins);
        let Some(menu) = self.menu.as_mut() else { return };
        let Some(start) = menu.start.as_mut() else { return };
        start.added.clone_from(&options.added_start_pins);
        start.slots.clone_from(&options.start_slots);
        start.drag = None;
        start.hidden.clone_from(&options.hidden_start_pins);
        if start.all { return; }
        start.folder = None;
        menu.popup = None;
        menu.rebuild();
        let _ = menu.fit().and_then(|_| menu.paint());
        menu.resume_start_refresh();
    }

    pub fn start_context(&mut self, x: i32, y: i32) -> Option<dock_context::Request> {
        let menu = self.menu.as_mut()?;
        if !menu.is_start() || menu.dismiss_popup() {
            return None;
        }
        let menu = self.menu.as_ref()?;
        let row = &menu.rows[menu.selected?];
        let Choice::Tile(tile) = &row.choice else { return None };
        if !tile.children.is_empty() {
            return None;
        }
        let pt = POINT { x: menu.at.0 + x, y: menu.at.1 + y };
        Some(dock_context::Request::new(self, menu.hwnd, &tile.path, row.divider && !menu.start.as_ref().is_some_and(|s| s.all), pt))
    }
}

impl Row {
    fn option(label: &str, icon: Icon, choice: Choice) -> Self {
        Self {
            label: label.into(),
            icon,
            choice,
            divider: false,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        }
    }
    pub(super) fn footer(&self) -> bool {
        matches!(
            self.choice,
            Choice::Account | Choice::Native | Choice::Downloads | Choice::Power | Choice::Tool(Tool::Settings(""))
        )
    }
    fn tile(t: Tile, rect: Rect, list: bool) -> Self {
        Self {
            rect,
            label: t.label.clone(),
            icon: Icon::App,
            choice: Choice::Tile(t),
            divider: list,
        }
    }
}

impl Start {
    pub(super) fn sliding(&self) -> bool {
        self.outgoing.is_some() || self.drag.as_ref().is_some_and(|d| d.dirty)
            || self.folder.as_ref().is_some_and(|f| f.closing || f.progress < 1.0)
    }

    pub(super) fn has_folder(&self) -> bool {
        self.folder.is_some()
    }
    pub(super) fn paint(
        &self,
        c: &mut crate::gfx::Canvas,
        b: Rect,
        rows: &[Row],
        selected: Option<usize>,
        accent: Color,
        scroll: f32,
        heat: f32,
        from: Option<Rect>,
    ) {
        let lift = 1.0 - (1.0 - heat).powi(3);
        let (main_rows, main_selected) = if let Some(f) = &self.folder {
            (f.behind.as_slice(), Some(f.origin))
        } else {
            (rows, selected)
        };
        let t = self.progress * self.progress * (3.0 - 2.0 * self.progress);
        let dir = if self.all { 1.0 } else { -1.0 };
        if let Some((previous, scroll)) = &self.outgoing {
            self.paint_main(c, b, previous, None, accent, *scroll, 0.0, !self.all, -dir * t * b.w, false, None);
        }
        self.paint_main(
            c,
            b,
            main_rows,
            main_selected,
            accent,
            scroll,
            if self.folder.is_some() { 1.0 } else { lift },
            self.all, dir * (1.0 - t) * b.w, true, if self.folder.is_none() { from } else { None },
        );
        let Some(f) = &self.folder else { return };
        let alpha = f.visibility();
        if alpha == 0.0 { return; }
        let dim = if c.look().light { 0.31 } else { 0.58 };
        c.fill_rrect(b, 15.0, Color::hex(0x06050B).with_alpha(dim * alpha));
        let shift = self.shift(rows, b, scroll);
        let draw = |c: &mut crate::gfx::Canvas<'_>| Self::paint_folder(c, f, rows, selected, accent, lift, shift);
        if alpha < 1.0 {
            c.layered(f.bounds, alpha, crate::gfx::scale_about(f.anchor, f.scale()), draw);
        } else {
            draw(c);
        }
    }
    fn paint_folder(c: &mut crate::gfx::Canvas, f: &Folder, rows: &[Row], selected: Option<usize>, accent: Color, lift: f32, shift: Option<drag::Shift>) {
        let card = f.bounds;
        c.fill_rrect(card, 21.0, Color::lerp(c.look().ground, accent, 0.075).with_alpha(0.96));
        c.stroke_rrect(card.inset(0.5, 0.5), 20.5, accent.with_alpha(0.35), 1.0);
        let icon = &rows[2];
        let action = &rows[1];
        let field = Rect::new(icon.rect.right() + 4.0, card.y + 12.0, action.rect.x - icon.rect.right() - 8.0, 32.0);
        let mut glyph = if f.icon == StartIcon::Apps { Icon::Folder } else { FOLDER_ICONS[icon_index(f.icon)].1 };
        let mut name = f.name.as_str();
        if let Some(edit) = &f.edit {
            glyph = FOLDER_ICONS[edit.icon].1;
            if !edit.name.is_empty() { name = &edit.name; }
            c.fill_rrect(field, 7.0, accent.with_alpha(0.14));
            c.fill_rect(Rect::new(field.x + 5.0, field.bottom() - 2.0, field.w - 10.0, 2.0), accent);
        }
        c.fill_rrect(icon.rect, 9.0, accent.with_alpha(if selected == Some(2) { 0.28 } else { 0.10 }));
        c.icon(glyph, icon.rect.inset(10.0, 6.0), accent);
        if selected == Some(2) { name = "Change icon"; }
        c.text(name, field.inset(5.0, 0.0), &TextStyle::new(15.0).weight(Weight::Semibold));
        c.fill_rrect(action.rect, 10.0, accent.with_alpha(if selected == Some(1) { 0.32 } else { 0.14 }));
        c.text(if f.edit.is_some() { "Save" } else { "Edit" }, action.rect, &TextStyle::new(13.0).center());
        let close = rows[0].rect;
        c.fill_rrect(close, 11.0, Color::white(if selected == Some(0) { 0.17 } else { 0.06 }));
        c.icon(Icon::Close, close.inset(8.0, 8.0), Color::white(0.88));
        c.fill_rect(Rect::new(f.view.x, card.y + 53.0, f.view.w, 1.0), Color::white(0.10));
        c.clip(f.view);
        for (i, row) in rows.iter().enumerate().skip(3) {
            let r = row.rect;
            if r.bottom() <= f.view.y || r.y >= f.view.bottom() {
                continue;
            }
            let Some(row) = Self::preview_row(c, rows, i, shift, accent) else { continue };
            let hot = shift.is_none() && selected == Some(i);
            if hot {
                c.fill_rrect(r.inset(1.0, 1.0), 12.0, accent.with_alpha(0.08 + 0.10 * lift));
                c.stroke_rrect(r.inset(1.5, 1.5), 11.5, accent.with_alpha(0.26 * lift), 1.0);
            }
            if let Choice::Tile(tile) = &row.choice {
                Self::paint_tile(c, r, row, tile, hot, accent, lift);
            }
        }
        c.unclip();
        if f.limit > 0.0 {
            let unit = f.view.h / (f.limit + f.view.h);
            c.fill_rrect(
                Rect::new(card.right() - 8.0, f.view.y + unit * f.offset, 2.0, f.view.h * unit),
                1.0,
                Color::white(0.38),
            );
        }
    }
    fn preview_row<'a>(c: &mut crate::gfx::Canvas, rows: &'a [Row], i: usize, shift: Option<drag::Shift>, accent: Color) -> Option<&'a Row> {
        let Some(shift) = shift else { return Some(&rows[i]) };
        if let Some(index) = shift.source(i) { return rows.get(index); }
        let gap = rows[i].rect.inset(3.0, 3.0);
        c.fill_rrect(gap, 11.0, accent.with_alpha(0.16));
        c.stroke_rrect(gap, 11.0, accent, 1.5);
        None
    }

    fn paint_tile(c: &mut crate::gfx::Canvas, r: Rect, row: &Row, tile: &Tile, hot: bool, accent: Color, lift: f32) {
        let mut ir = if row.divider {
            Rect::new(r.x + 9.0, r.y + 9.0, 28.0, 28.0)
        } else {
            Rect::new(r.center().x - 17.0, r.y + 9.0, 34.0, 34.0)
        };
        if hot {
            ir = ir.inset(-1.2 * lift, -1.2 * lift);
            ir.y -= 1.3 * lift;
        }
        if !tile.children.is_empty() && tile.folder_icon != StartIcon::Apps {
            c.fill_rrect(ir, 8.0, accent.with_alpha(0.16));
            c.icon(FOLDER_ICONS[icon_index(tile.folder_icon)].1, ir.inset(6.0, 6.0), accent);
        } else if !tile.children.is_empty() {
            c.fill_rrect(ir, 8.0, Color::white(0.15));
            for (j, child) in tile.children.iter().take(4).enumerate() {
                let u = ir.w / 34.0;
                let sub = Rect::new(
                    ir.x + (4.0 + (j % 2) as f32 * 14.0) * u,
                    ir.y + (4.0 + (j / 2) as f32 * 14.0) * u,
                    12.0 * u,
                    12.0 * u,
                );
                if let Some(img) = &child.icon {
                    c.image(img, sub, 1.0);
                } else {
                    c.icon(Icon::App, sub, accent);
                }
            }
        } else if let Some(img) = &tile.icon {
            c.image(img, ir, 3.0);
        } else {
            c.icon(Icon::App, ir, accent);
        }
        if row.divider {
            c.text(&row.label, Rect::new(r.x + 48.0, r.y, r.w - 56.0, r.h), &TextStyle::new(14.0));
        } else {
            c.text(
                &row.label,
                Rect::new(r.x + 2.0, r.y + 43.0, r.w - 4.0, 31.0),
                &TextStyle::new(12.0).center().wrap(),
            );
        }
    }
    fn paint_main(
        &self,
        c: &mut crate::gfx::Canvas,
        b: Rect,
        rows: &[Row],
        selected: Option<usize>,
        accent: Color,
        scroll: f32,
        lift: f32,
        all: bool,
        dx: f32,
        current: bool,
        from: Option<Rect>,
    ) {
        c.clip(Rect::new(1.0, 5.0, b.w - 2.0, b.h - FOOTER - 5.0));
        c.translate(dx, 0.0);
        c.clip(Rect::new(0.0, 0.0, b.w, b.h - FOOTER));
        let count = rows.len().saturating_sub(5);
        if all {
            c.text("All apps", Rect::new(25.0, 10.0, b.w - 144.0, 34.0), &TextStyle::new(18.0).weight(Weight::Semibold));
            let field = Rect::new(19.0, 49.0, b.w - 38.0, 36.0);
            c.fill_rrect(field, 10.0, Color::white(0.085));
            c.fill_rrect(Rect::new(field.x + 8.0, field.bottom()-2.0, field.w-16.0, 2.0), 1.0, accent);
            c.icon(Icon::Search, Rect::new(31.0, 59.0, 16.0, 16.0), accent);
            let hint = self.query.is_empty();
            c.text(if hint { "Search apps" } else { &self.query }, Rect::new(56.0, field.y, b.w - 86.0, 36.0),
                &TextStyle::new(14.0).color(Color::white(if hint { 0.62 } else { 1.0 })));
            if count == 1 {
                c.text("No matching apps", Rect::new(28.0, 108.0, b.w - 56.0, 36.0), &TextStyle::new(14.0));
            }
        } else {
        c.translate(0.0, -scroll);
        let title = TextStyle::new(18.0).weight(Weight::Semibold);
        c.text("Pinned", Rect::new(25.0, 10.0, b.w - 180.0, 34.0), &title);
        let caption = TextStyle::new(13.0).color(Color::white(0.78));
        if !self.has_pins {
            let message = if self.layout.as_ref().is_some_and(|v| !v.pinned.is_empty()) {
                "All pins are hidden in Oyenza"
            } else if self.layout.is_some() {
                "Right-click an app in All apps to pin it here"
            } else {
                "Loading your apps…"
            };
            let y = if !self.hidden.is_empty() && b.w < 370.0 { 94.0 } else { 58.0 };
            c.text(message, Rect::new(25.0, y, b.w - 50.0, 42.0), &caption);
        }
        if let Some(y) = self.recommended {
            c.fill_rect(Rect::new(25.0, y, b.w - 50.0, 1.0), Color::white(0.11));
            c.text("Recommended", Rect::new(25.0, y + 4.0, b.w - 50.0, 36.0), &title);
            c.text("Recently added", Rect::new(25.0, y + 4.0, b.w - 50.0, 36.0), &caption.right());
        }
        }
        let shift = if self.folder.is_none() && current { self.shift(rows, b, scroll) } else { None };
        for (i, row) in rows[..count].iter().enumerate() {
            if all && i == 1 {
                c.clip(Rect::new(1.0, 92.0, b.w - 2.0, (b.h - FOOTER - 92.0).max(0.0)));
                c.translate(0.0, -scroll);
            }
            let r = row.rect;
            if !(all && i == 0) && (r.bottom() < scroll || r.y >= scroll + b.h - FOOTER) {
                continue;
            }
            let Some(row) = Self::preview_row(c, rows, i, shift, accent) else { continue };
            let hot = shift.is_none() && Some(i) == selected;
            if hot {
                let h = highlight(from, r, lift);
                c.fill_rrect(h.inset(1.0, 1.0), 11.0, Color::white(0.075 + 0.06 * lift));
                c.stroke_rrect(h.inset(1.5, 1.5), 10.5, accent.with_alpha(0.12 * lift), 1.0);
            }
            let Choice::Tile(tile) = &row.choice else {
                if !hot {
                    c.fill_rrect(r, 10.0, Color::white(0.06));
                }
                c.icon(row.icon, Rect::new(r.x + 12.0, r.y + 8.0, 14.0, 14.0), accent);
                c.text(&row.label, Rect::new(r.x + 34.0, r.y, r.w - 36.0, r.h), &TextStyle::new(13.0));
                continue;
            };
            if all {
                let mut app = tile.clone();
                app.icon = app_icon(&tile.path);
                Self::paint_tile(c, r, row, &app, hot, accent, lift);
            } else {
                Self::paint_tile(c, r, row, tile, hot, accent, lift);
            }
        }
        if all && count > 1 { c.unclip(); }
        c.unclip();
        c.reset_transform();
        c.unclip();
        if !current { return; }
        let base = b.h - FOOTER;
        c.fill_rrect(Rect::new(7.0, base, b.w - 14.0, FOOTER - 7.0), 12.0, accent.with_alpha(0.065));
        for (j, row) in rows[count..].iter().enumerate() {
            let r = row.rect;
            let hot = selected == Some(count + j);
            let power = matches!(row.choice, Choice::Power);
            let tint = if power {
                Color::hex(if c.look().light { 0xBA2944 } else { 0xFF929F })
            } else {
                accent
            };
            let dy = if hot { lift * 2.0 } else { 0.0 };
            if hot || power {
                c.fill_rrect(r, 13.0, tint.with_alpha(if hot { 0.12 + 0.12 * lift } else { 0.10 }));
            }
            let mut p = r.center();
            p.y -= dy;
            if j == 0 {
                p.x = r.x + 22.0;
                let profile = self.layout.as_ref().map(|l| &l.profile);
                if let Some(photo) = profile.and_then(|u| u.photo.as_ref()) {
                    c.image(photo, Rect::from_center(p, 36.0, 36.0), 18.0);
                } else {
                c.fill_circle(p, 16.0, accent.with_alpha(0.26));
                let initial = row.label.chars().next().unwrap_or('?').to_uppercase().to_string();
                c.text(
                    &initial,
                    Rect::from_center(p, 32.0, 32.0),
                    &TextStyle::new(16.0).center().weight(Weight::Semibold),
                );
                }
                if r.w > 55.0 {
                    c.text(
                        &row.label,
                        Rect::new(r.x + 46.0, r.y + 2.0, r.w - 48.0, 22.0),
                        &TextStyle::new(14.0).weight(Weight::Semibold),
                    );
                    c.text(
                        profile.map(|u| u.email.as_str()).filter(|s| !s.is_empty()).unwrap_or("My account"),
                        Rect::new(r.x + 46.0, r.y + 22.0, r.w - 48.0, 17.0),
                        &TextStyle::new(12.0).color(Color::white(0.66)),
                    );
                }
            } else if power {
                if hot && lift > 0.20 {
                    let tip = Rect::new(b.w - 79.0, r.y - 33.0, 68.0, 27.0);
                    c.fill_rrect(tip, 9.0, Color::black(0.99));
                    c.text("Power", tip, &TextStyle::new(12.0).center());
                }
                use poni_core::geom::Point;
                c.icon(Icon::Circle, Rect::from_center(p, 22.0, 22.0), tint);
                c.line(
                    Point::new(p.x, p.y - 11.0),
                    Point::new(p.x, p.y - 1.0),
                    Color::lerp(c.look().ground, tint, 0.12),
                    6.0,
                );
                c.line(Point::new(p.x, p.y - 10.0), Point::new(p.x, p.y - 1.0), tint, 2.0);
            } else {
                if hot && lift > 0.20 {
                    let style = TextStyle::new(12.0).center();
                    let width = c.measure(&row.label, &style, 155.0).0 + 22.0;
                    let tip = Rect::new((p.x - width * 0.5).min(b.w - width - 10.0), r.y - 33.0, width, 27.0);
                    c.fill_rrect(tip, 9.0, Color::black(0.99));
                    c.stroke_rrect(tip, 9.0, Color::white(0.17), 1.0);
                    c.text(&row.label, tip, &style);
                }
                c.icon(row.icon, Rect::from_center(p, 18.0, 18.0), tint);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Tool {
    Settings(&'static str),
    Program(&'static str),
    Key(u8),
    Terminal(bool),
    PowerMenu,
    MainMenu,
    Power(&'static str),
}
pub(super) fn win_x(add: &mut impl FnMut(&str, Icon, Choice, bool)) {
    use Tool::*;
    for (label, icon, action, divider) in [
        ("Installed apps", Icon::App, Settings("appsfeatures"), false),
        ("Mobility Center", Icon::Screen, Program("mblctr.exe"), false),
        ("Power Options", Icon::Bolt, Settings("powersleep"), false),
        ("Event Viewer", Icon::ListChecks, Program("eventvwr.msc"), false),
        ("System", Icon::Cpu, Settings("about"), false),
        ("Device Manager", Icon::Sliders, Program("devmgmt.msc"), false),
        ("Network Connections", Icon::Transfer, Settings("network-status"), false),
        ("Disk Management", Icon::Disk, Program("diskmgmt.msc"), false),
        ("Computer Management", Icon::AppWindow, Program("compmgmt.msc"), false),
        ("Terminal", Icon::Script, Terminal(false), false),
        ("Terminal (Admin)", Icon::Lock, Terminal(true), false),
        ("Task Manager", Icon::Gauge, Program("taskmgr.exe"), true),
        ("Settings", Icon::Gear, Settings(""), false),
        ("File Explorer", Icon::Folder, Key(b'E'), false),
        ("Search", Icon::Search, Key(b'S'), false),
        ("Run", Icon::Open, Key(b'R'), false),
        ("Shut down or sign out   ›", Icon::Stop, PowerMenu, true),
        ("Desktop", Icon::Screen, Key(b'D'), false),
    ] {
        add(label, icon, Choice::Tool(action), divider);
    }
}
impl Tool {
    pub(super) fn run(self) {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        #[cfg(test)]
        assert!(!matches!(self, Self::Power(_)), "menu tests must stop before a power command");
        match self {
            Self::Settings(page) => {
                let _ = Command::new("explorer.exe").arg(format!("ms-settings:{page}")).spawn();
            }
            Self::Program(name) => {
                crate::shell::open(&format!(r"{}\System32\{name}", std::env::var("SystemRoot").unwrap_or_default()));
            }
            Self::Key(key) => DockWindow::win_key(Some(key)),
            Self::Terminal(admin) => crate::shell::open_terminal(admin),
            Self::Power("sleep") => unsafe {
                let _ = windows::Win32::System::Power::SetSuspendState(false, false, false);
            },
            Self::Power(op) => {
                let mut cmd = Command::new("shutdown.exe");
                cmd.creation_flags(0x08000000).arg(op);
                if matches!(op, "/s" | "/r") {
                    cmd.args(["/t", "0"]);
                }
                let _ = cmd.spawn();
            }
            _ => {}
        }
    }
}
