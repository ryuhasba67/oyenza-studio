//! Local Start layout edits. Keep the rows stable until the mouse is released.
use super::*;

pub(super) struct Drag {
    row: usize,
    down: Point,
    at: Point,
    moved: bool,
    pub(super) dirty: bool,
}

#[derive(Clone, Copy)]
enum Target {
    Into(usize),
    Insert(usize),
    Child(usize),
    Extract,
}

fn pinned(row: &Row) -> Option<&Tile> {
    match &row.choice {
        Choice::Tile(t) if !row.divider => Some(t),
        _ => None,
    }
}

pub(super) fn slots(rows: &[Row]) -> Vec<StartSlot> {
    rows.iter().filter_map(pinned).map(|t| {
        if t.children.is_empty() {
            StartSlot { icon: Default::default(), folder: None, paths: vec![t.path.clone()] }
        } else {
            StartSlot { icon: t.folder_icon, folder: Some(t.label.clone()), paths: t.children.iter().map(|c| c.path.clone()).collect() }
        }
    }).collect()
}

pub(super) fn slot_at(rows: &[Row], i: usize) -> usize {
    rows[..i].iter().filter_map(pinned).count()
}

// Map each painted cell back to its original tile. Hit testing and the
// persisted order still use the original rows until mouse-up.
#[derive(Clone, Copy)]
pub(super) struct Shift { from: usize, to: usize }

impl Shift {
    pub(super) fn source(self, cell: usize) -> Option<usize> {
        if cell == self.to { None }
        else if (self.from..self.to).contains(&cell) { Some(cell + 1) }
        else if self.to < cell && cell <= self.from { Some(cell - 1) }
        else { Some(cell) }
    }
}

#[test]
fn shift_previews_both_directions_and_keeps_other_cells() {
    let order = |from, to| (0..5).map(|i| Shift { from, to }.source(i)).collect::<Vec<_>>();
    assert_eq!(order(1, 3), [Some(0), Some(2), Some(3), None, Some(4)]);
    assert_eq!(order(3, 1), [Some(0), None, Some(1), Some(2), Some(4)]);
}

impl Start {
    pub(super) fn shift(&self, rows: &[Row], b: Rect, scroll: f32) -> Option<Shift> {
        let d = self.drag.as_ref().filter(|d| d.moved)?;
        pinned(rows.get(d.row)?)?;
        let to = match self.drop_target(rows, b, scroll)? {
            Target::Insert(i) => i - usize::from(i > d.row),
            Target::Child(i) => i,
            _ => return None,
        };
        (to != d.row).then_some(Shift { from: d.row, to })
    }

    fn drop_target(&self, rows: &[Row], b: Rect, scroll: f32) -> Option<Target> {
        let d = self.drag.as_ref()?;
        let p = d.at;
        if !b.contains(p) { return None; }
        if let Some(f) = &self.folder {
            if !f.bounds.contains(p) { return Some(Target::Extract); }
            if !f.view.contains(p) { return None; }
            return rows.iter().position(|r| pinned(r).is_some() && r.rect.contains(p)).map(Target::Child);
        }
        if p.y >= b.h - FOOTER { return None; }
        // A recent app can already be pinned in a folder. Don't promise a
        // drop that would be rejected on release.
        if rows[d.row].divider {
            let Choice::Tile(source) = &rows[d.row].choice else { return None };
            if rows.iter().filter_map(pinned).any(|t| t.path.eq_ignore_ascii_case(&source.path)
                || t.children.iter().any(|child| child.path.eq_ignore_ascii_case(&source.path))) {
                return None;
            }
        }
        let p = Point::new(p.x, p.y + scroll);
        let folder = pinned(&rows[d.row]).is_some_and(|t| !t.children.is_empty());
        let mut end = 0;
        for (i, row) in rows.iter().enumerate() {
            if pinned(row).is_none() { continue; }
            let r = row.rect;
            if r.contains(p) {
                let x = (p.x - r.x) / r.w;
                if !folder && (0.22..0.78).contains(&x) { return Some(Target::Into(i)); }
                return Some(Target::Insert(i + usize::from(x >= 0.5)));
            }
            end = i + 1;
        }
        (p.y >= 42.0 && p.y < self.recommended.unwrap_or(b.h - FOOTER + scroll)).then_some(Target::Insert(end))
    }

    pub(in crate::dock_host::dock_menu) fn paint_drag(&self, c: &mut crate::gfx::Canvas, b: Rect, rows: &[Row], accent: Color, scroll: f32) {
        let Some(d) = self.drag.as_ref().filter(|d| d.moved) else { return };
        let Some(Choice::Tile(tile)) = rows.get(d.row).map(|r| &r.choice) else { return };
        let target = self.drop_target(rows, b, scroll);
        let hint = match target {
            Some(Target::Into(i)) if i != d.row => {
                let mut r = rows[i].rect;
                r.y -= scroll;
                c.fill_rrect(r, 12.0, accent.with_alpha(0.22));
                c.stroke_rrect(r.inset(1.0, 1.0), 11.0, accent, 1.5);
                let dest = pinned(&rows[i]).unwrap();
                let count = dest.children.len().max(1) + 1;
                let badge = Rect::new(r.right() - 30.0, r.y + 4.0, 26.0, 20.0);
                c.fill_rrect(badge, 10.0, accent);
                c.text(&count.to_string(), badge, &TextStyle::new(12.0).center().weight(Weight::Bold).color(palette::ON_ACCENT));
                if dest.children.is_empty() { "Create folder" } else { "Add to folder" }
            }
            Some(Target::Insert(i)) if !rows[d.row].divider && (i == d.row || i == d.row + 1) => "No change",
            Some(Target::Insert(i)) => {
                if let Some(row) = rows.get(i).filter(|r| pinned(r).is_some()) {
                    c.fill_rrect(Rect::new(row.rect.x, row.rect.y - scroll + 5.0, 3.0, 66.0), 1.5, accent);
                } else if let Some(row) = rows.iter().rev().find(|r| pinned(r).is_some()) {
                    c.fill_rrect(Rect::new(row.rect.right() - 3.0, row.rect.y - scroll + 5.0, 3.0, 66.0), 1.5, accent);
                }
                if rows[d.row].divider { "Pin to Start" } else { "Move here" }
            }
            Some(Target::Child(i)) if i != d.row => {
                c.stroke_rrect(rows[i].rect.inset(2.0, 2.0), 12.0, accent, 1.5);
                "Move here"
            }
            Some(Target::Extract) => "Move to Pinned",
            _ => "Cancel",
        };
        let y = if d.at.y >= 92.0 { d.at.y - 84.0 } else { d.at.y + 44.0 };
        let card = Rect::new((d.at.x - 92.0).clamp(4.0, (b.w - 188.0).max(4.0)),
            y.clamp(4.0, (b.h - 54.0).max(4.0)), 184.0, 50.0);
        c.fill_rrect(card, 12.0, Color::lerp(c.look().ground, accent, 0.08).with_alpha(0.98));
        c.stroke_rrect(card, 12.0, accent.with_alpha(0.8), 1.0);
        let icon = Rect::new(card.x + 10.0, card.y + 12.0, 26.0, 26.0);
        if let Some(img) = &tile.icon { c.image(img, icon, 3.0); }
        else { c.icon(if tile.children.is_empty() { Icon::App } else { Icon::Folder }, icon, accent); }
        c.text(hint, Rect::new(card.x + 44.0, card.y + 5.0, 132.0, 20.0),
            &TextStyle::new(13.0).weight(Weight::Semibold).color(accent));
        let name = match target {
            Some(Target::Into(i)) if i != d.row => &rows[i].label,
            _ => &rows[d.row].label,
        };
        c.text(name, Rect::new(card.x + 44.0, card.y + 25.0, 132.0, 18.0), &TextStyle::new(12.0));
    }
}

impl Menu {
    #[cfg(test)]
    pub(in crate::dock_host) fn test_tile(&self, label: &str) -> (i32, i32) {
        let row = self.rows.iter().find(|r| r.label == label && matches!(r.choice, Choice::Tile(_)))
            .unwrap_or_else(|| panic!("no tile {label}"));
        let p = row.rect.center();
        let y = p.y - if self.in_folder() { 0.0 } else { self.scroll };
        ((p.x * self.scale).round() as i32, (y * self.scale).round() as i32)
    }

    pub(crate) fn begin_start_drag(&mut self, x: i32, y: i32) -> bool {
        let Some(s) = &mut self.start else { return false };
        s.cancelled_drag = false;
        if s.all || s.folder.as_ref().is_some_and(|f| f.edit.is_some()) || self.popup.is_some() || self.child.is_some() || s.sliding() { return false; }
        self.point(x, y);
        let Some(row) = self.selected else { return false };
        if !matches!(self.rows[row].choice, Choice::Tile(_)) { return false; }
        let down = Point::new(x as f32 / self.scale, y as f32 / self.scale);
        self.start.as_mut().unwrap().drag = Some(Drag { row, down, at: down, moved: false, dirty: false });
        true
    }

    pub(crate) fn dragging_start(&self) -> bool {
        self.start.as_ref().is_some_and(|s| s.drag.is_some())
    }

    pub(crate) fn move_start_drag(&mut self, x: i32, y: i32) -> bool {
        let Some(d) = self.start.as_mut().and_then(|s| s.drag.as_mut()) else { return false };
        d.at = Point::new(x as f32 / self.scale, y as f32 / self.scale);
        d.moved |= (d.at.x - d.down.x).hypot(d.at.y - d.down.y) >= 7.0;
        d.dirty = d.moved;
        true
    }

    pub(crate) fn cancel_start_drag(&mut self) {
        let Some(s) = &mut self.start else { return };
        if let Some(d) = s.drag.take() {
            s.cancelled_drag = true;
            if d.moved { let _ = self.paint(); }
        }
    }

    pub(crate) fn cancelled_start_release(&mut self) -> bool {
        self.start.as_mut().is_some_and(|s| std::mem::take(&mut s.cancelled_drag))
    }

    // False lets a click through. A drag, even one cancelled by a bad target,
    // must never launch the app under the mouse.
    pub(crate) fn end_start_drag(&mut self, x: i32, y: i32, options: &mut DockOptions) -> bool {
        if !self.move_start_drag(x, y) { return false; }
        let s = self.start.as_mut().unwrap();
        let dest = s.drop_target(&self.rows, self.bounds, self.scroll);
        let d = s.drag.take().unwrap();
        if !d.moved { return false; }
        let edited = match (dest, &s.folder) {
            (Some(Target::Extract | Target::Child(_)), Some(f)) => {
                let mut list = slots(&f.behind);
                let i = slot_at(&f.behind, f.origin);
                let group = &mut list[i];
                let path = group.paths.remove(slot_at(&self.rows, d.row));
                if let Some(Target::Child(j)) = dest {
                    group.paths.insert(slot_at(&self.rows, j), path);
                } else {
                    list.insert(i + 1, StartSlot { icon: Default::default(), folder: None, paths: vec![path] });
                    if list[i].paths.is_empty() { list.remove(i); }
                }
                Some(list)
            }
            (Some(target @ (Target::Into(_) | Target::Insert(_))), None) => {
                let mut list = slots(&self.rows);
                let source = &self.rows[d.row];
                let mut index = slot_at(&self.rows, match target {
                    Target::Into(i) | Target::Insert(i) => i,
                    _ => unreachable!(),
                });
                if matches!(target, Target::Into(i) if i == d.row) {
                    let _ = self.paint();
                    return true;
                }
                let item = if pinned(source).is_some() {
                    let i = slot_at(&self.rows, d.row);
                    if i < index { index -= 1; }
                    list.remove(i)
                } else {
                    let Choice::Tile(t) = &source.choice else { unreachable!() };
                    if list.iter().any(|slot| slot.paths.iter().any(|p| p.eq_ignore_ascii_case(&t.path))) {
                        let _ = self.paint();
                        return true;
                    }
                    dock_start::StartPin::add(options, &t.path);
                    StartSlot { icon: Default::default(), folder: None, paths: vec![t.path.clone()] }
                };
                if matches!(target, Target::Into(_)) {
                    let group = &mut list[index];
                    group.folder.get_or_insert_with(|| "Folder".into());
                    group.paths.extend(item.paths);
                } else { list.insert(index, item); }
                Some(list)
            }
            _ => None,
        };
        if let Some(list) = edited { options.start_slots = list; }
        let _ = self.paint();
        true
    }
}
