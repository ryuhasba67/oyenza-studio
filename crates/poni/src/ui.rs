//! Immediate-mode widgets on top of [`Canvas`].
//!
//! Pages call `ui.button(id, rect)` etc. while drawing; every interactive
//! region is recorded as a [`Hit`]. Mouse presses/releases from the window are
//! resolved against the previous frame's hits, so a click shows up as
//! `clicked == true` on the next frame (the app always repaints after input).

use crate::feedback::{Feedback, Motion};
use crate::gfx::{Align, Canvas, TextStyle, Weight};
use crate::icons::Icon;
use poni_core::geom::{palette, Color, Point, Rect};

pub type WidgetId = u64;

/// Stable widget id from a string (FNV-1a).
pub fn wid(s: &str) -> WidgetId {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Widget id for the `n`-th item of a list.
pub fn wid_n(s: &str, n: u64) -> WidgetId {
    wid(s) ^ n.wrapping_mul(0x9E3779B97F4A7C15)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyInput {
    Char(char),
    Backspace,
    Delete,
    Enter,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// Ctrl+V (paste from clipboard; the app supplies the text as chars).
    SelectAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorKind {
    Arrow,
    Hand,
    Text,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: WidgetId,
    pub rect: Rect,
    pub cursor: CursorKind,
}

/// Input state owned by the app and shared with widgets.
#[derive(Debug, Default)]
pub struct Input {
    /// Cursor position in canvas DIPs (None when outside the island).
    pub mouse: Option<Point>,
    /// Left button is held.
    pub down: bool,
    /// Widget under the cursor when the button went down.
    pub pressed_id: Option<WidgetId>,
    /// The left button went down since the last frame (valid for one frame).
    pub just_pressed: bool,
    pub press_pos: Option<Point>,
    /// Click resolved on mouse-up (valid for exactly one frame).
    pub clicked: Option<(WidgetId, MouseButton)>,
    /// Widget that was held when the left button came up, and where it came
    /// up, even off the widget (a slider drag; valid for exactly one frame).
    pub released: Option<(WidgetId, Point)>,
    /// Mouse-wheel notches this frame (+ = away from user).
    pub wheel: f32,
    /// Keys typed while a text field has focus.
    pub keys: Vec<KeyInput>,
    /// Widget that owns keyboard focus.
    pub focused: Option<WidgetId>,
    /// Caret position (chars) inside the focused field.
    pub caret: usize,
    pub still: bool,
    pub feedback: Vec<Motion>,
    pub last_slider: Option<(WidgetId, f32)>,
}

impl Input {
    pub fn cancel_press(&mut self) {
        self.down = false;
        self.pressed_id = None;
        self.just_pressed = false;
        self.press_pos = None;
        self.released = None;
        self.clicked = None;
        self.last_slider = None;
    }

    // Animation frames during a drag must not repeat volume commands.
    fn slider_change(&mut self, id: WidgetId, value: f32) -> bool {
        let previous = self.last_slider.replace((id, value));
        self.just_pressed || previous != Some((id, value))
    }

    fn scrub(&mut self, id: WidgetId, r: Rect, slider: bool) -> (Scrub, bool) {
        let frac = |p: Point| if r.w > 0.0 { ((p.x - r.x) / r.w).clamp(0.0, 1.0) } else { 0.0 };
        let pressed = self.down && self.pressed_id == Some(id);
        let began = pressed && self.just_pressed;
        // WM_MOUSELEAVE can precede the next captured move. Keep the last
        // position instead of jumping back to a delayed audio/player value.
        let held = if pressed {
            self.mouse.map(frac)
                .or_else(|| self.last_slider.filter(|&(key, _)| key == id && !began).map(|(_, v)| v))
                .or_else(|| self.press_pos.map(frac))
        } else { None };
        let released = self.released.filter(|(key, _)| *key == id).map(|(_, p)| frac(p));
        let moved = held.or(released).filter(|&v| self.slider_change(id, v));
        let changed = if slider { moved } else { None };
        (Scrub { held, released, began, changed }, held.is_some() && moved.is_some())
    }

    /// Called after each frame: one-shot inputs are consumed.
    pub fn end_frame(&mut self) {
        if !self.down {
            self.last_slider = None;
        }
        self.clicked = None;
        self.released = None;
        self.just_pressed = false;
        self.wheel = 0.0;
        self.keys.clear();
        self.feedback.retain_mut(|m| std::mem::take(&mut m.seen) && m.active());
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Resp {
    pub hovered: bool,
    /// Held down on this widget.
    pub pressed: bool,
    pub clicked: bool,
    pub rclicked: bool,
    /// While pressed: distance moved since the press (DIPs).
    pub drag: Option<(f32, f32)>,
}

#[test]
fn slider_sends_each_position_once_per_drag() {
    let mut input = Input { down: true, ..Input::default() };
    assert!(input.slider_change(1, 0.5));
    input.end_frame();
    assert!(!input.slider_change(1, 0.5));
    assert!(input.slider_change(1, 0.7));
    input.down = false;
    assert!(input.slider_change(1, 0.5));
    input.end_frame();
    assert!(input.slider_change(1, 0.5));
}

#[test]
fn tracks_follow_drag_reverse_leave_and_release_without_repeating() {
    for (dpi, hz) in [(96, 60), (120, 120), (144, 144), (192, 240)] {
        let scale = dpi as f32 / 96.0;
        let r = Rect::new(12.0, 8.0, 256.0, 6.0);
        for (name, slider) in [("ctl.volume", true), ("ctl.session", true), ("settingswin.aura", true), ("media_seek", false)] {
            let id = wid(name);
            let mut input = Input { down: true, just_pressed: true, pressed_id: Some(id), ..Default::default() };
            for i in (0..=hz).chain((0..hz).rev()) {
                let x = ((r.x + r.w * i as f32 / hz as f32) * scale).round() / scale;
                input.mouse = Some(Point::new(x, r.y));
                let (s, moving) = input.scrub(id, r, slider);
                assert_eq!(s.held, Some((x - r.x) / r.w));
                assert!(moving && s.released.is_none());
                assert_eq!(s.changed.is_some(), slider);
                input.end_frame();
                input.mouse = None;
                let (still, moving) = input.scrub(id, r, slider);
                assert!(!moving && still.changed.is_none());
                assert_eq!(still.held, s.held);
            }
            input.down = false;
            input.released = Some((id, Point::new(400.0, -20.0)));
            let (s, moving) = input.scrub(id, r, slider);
            assert_eq!(s.released, Some(1.0));
            assert_eq!(s.changed, slider.then_some(1.0));
            assert!(!moving);
            input.end_frame();
            assert!(input.scrub(id, r, slider).0.released.is_none());
        }
    }
}

#[test]
fn slider_tap_between_frames_and_cancelled_capture() {
    let r = Rect::new(0.0, 0.0, 80.0, 5.0);
    let mut input = Input { just_pressed: true, released: Some((3, Point::new(20.0, 3.0))), ..Default::default() };
    assert_eq!(input.scrub(3, r, true).0.changed, Some(0.25));
    input.end_frame();
    input.pressed_id = Some(3);
    input.down = true;
    input.mouse = Some(Point::new(40.0, 3.0));
    assert_eq!(input.scrub(3, r, true).0.changed, Some(0.5));
    input.cancel_press();
    let (s, moving) = input.scrub(3, r, true);
    assert!(!moving && s.held.is_none() && s.released.is_none() && s.changed.is_none());
}

/// What a seekable [`Ui::progress_bar`] did this frame (fractions 0..=1).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scrub {
    /// Held down: where the pointer is along the bar.
    pub held: Option<f32>,
    /// Let go: where to seek.
    pub released: Option<f32>,
    /// The press on the bar began this frame.
    pub began: bool,
    /// A new slider position, including a tap or the last movement on release.
    pub changed: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextInputResp {
    pub focused: bool,
    pub submitted: bool,
    pub cancelled: bool,
    pub changed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum InputLook {
    Box,
    Row { accent: Color, icon: Option<Icon> },
}

/// The button system: two heights and three looks.
pub const PILL_SMALL: f32 = 28.0;
pub const PILL_REGULAR: f32 = 34.0;
/// Gap between neighbouring capsules.
pub const PILL_GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PillStyle {
    /// Secondary utility (Clear, Undo, …): neutral fill, dim label that brightens on hover.
    Utility,
    /// A page action: neutral fill, full-white label.
    Neutral,
    /// The page's one primary action: accent at 0.20 fill, accent label.
    Primary(Color),
    /// A utility capsule whose label is in an accent colour (e.g. "Undo").
    UtilityAccent(Color),
}

pub struct Ui<'a, 'g> {
    pub c: &'a mut Canvas<'g>,
    pub input: &'a mut Input,
    pub hits: &'a mut Vec<Hit>,
    /// Monotonic seconds.
    pub now: f64,
    repaint: bool,
    animating: bool,
    live: bool,
    wants_focus: Option<bool>,
}

impl<'a, 'g> Ui<'a, 'g> {
    pub fn new(c: &'a mut Canvas<'g>, input: &'a mut Input, hits: &'a mut Vec<Hit>, now: f64) -> Self {
        Self { c, input, hits, now, repaint: false, animating: false, live: false, wants_focus: None }
    }

    /// Ask for one more frame (e.g. after a state change).
    pub fn request_repaint(&mut self) {
        self.repaint = true;
    }

    /// Ask for continuous frames while something moves (e.g. a lyric scroll).
    pub fn request_anim(&mut self) {
        self.animating = true;
    }

    /// Ask for slow ambient frames (~30 fps) while something drifts steadily,
    /// e.g. a progress bar while music plays. Paused when the screen is off.
    pub fn request_live(&mut self) {
        self.live = true;
    }

    pub fn live_requested(&self) -> bool {
        self.live
    }

    pub fn repaint_requested(&self) -> bool {
        self.repaint
    }

    pub fn anim_requested(&self) -> bool {
        self.animating
    }

    /// `Some(true)` = a text field wants keyboard focus, `Some(false)` = release it.
    pub fn focus_request(&self) -> Option<bool> {
        self.wants_focus
    }

    pub fn hovered(&self, r: Rect) -> bool {
        self.input.mouse.is_some_and(|m| r.contains(m))
    }

    /// Register an interactive region and get its state.
    pub fn interact(&mut self, id: WidgetId, r: Rect, cursor: CursorKind) -> Resp {
        self.hits.push(Hit { id, rect: r, cursor });
        let hovered = self.hovered(r);
        let pressed = self.input.down && self.input.pressed_id == Some(id);
        let clicked = self.input.clicked == Some((id, MouseButton::Left));
        let rclicked = self.input.clicked == Some((id, MouseButton::Right));
        if clicked || rclicked {
            self.repaint = true;
        }
        let drag = if pressed {
            match (self.input.press_pos, self.input.mouse) {
                (Some(a), Some(b)) => Some((b.x - a.x, b.y - a.y)),
                _ => None,
            }
        } else {
            None
        };
        Resp { hovered, pressed, clicked, rclicked, drag }
    }

    /// Invisible clickable area.
    pub fn button(&mut self, id: WidgetId, r: Rect) -> Resp {
        self.interact(id, r, CursorKind::Hand)
    }

    /// Only controls that draw feedback keep motion, and only until the pointer leaves and they settle.
    pub fn action(&mut self, id: WidgetId, r: Rect) -> (Resp, Feedback) {
        let resp = self.button(id, r);
        let motions = &mut self.input.feedback;
        let m = if let Some(i) = motions.iter().position(|m| m.id == id) {
            &mut motions[i]
        } else if resp.hovered || resp.pressed || resp.clicked {
            let mut m = Motion::default();
            m.id = id;
            motions.push(m);
            motions.last_mut().unwrap()
        } else {
            return (resp, Feedback::default());
        };
        let fx = m.sample(self.now, resp.hovered, resp.pressed, resp.clicked, self.input.still);
        self.animating |= m.moving();
        (resp, fx)
    }

    pub fn switch_position(&mut self, id: WidgetId, on: bool) -> f32 {
        let target = if on { 1.0 } else { 0.0 };
        let Some(m) = self.input.feedback.iter_mut().find(|m| m.id == id) else { return target };
        let k = m.switch_position(target, self.input.still);
        self.animating |= m.sliding();
        k
    }

    /// Round icon button with hover/pressed background.
    pub fn icon_button(&mut self, id: WidgetId, r: Rect, icon: Icon, color: Color, icon_size: f32) -> Resp {
        let (resp, fx) = self.action(id, r);
        let bg = fx.tint(Color::white(0.0), palette::SURFACE_HOVER, palette::SURFACE_PRESSED);
        if bg.a > 0.0 {
            let face = fx.surface(r);
            self.c.fill_rrect(face, face.h.min(face.w) / 2.0, bg);
        }
        let ir = fx.icon(Rect::from_center(r.center(), icon_size, icon_size));
        self.c.icon(icon, ir, color);
        if icon == Icon::Screen && fx.depth > 0.0 {
            self.c.icon(Icon::ScreenLight, ir, color.mul_alpha(fx.depth));
        }
        resp
    }

    /// Filled capsule button with an optional leading icon.
    pub fn pill_button(&mut self, id: WidgetId, r: Rect, label: &str, icon: Option<Icon>, fill: Color, text: Color) -> Resp {
        let (resp, fx) = self.action(id, r);
        let f = fx.tint(fill, Color::lerp(fill, Color::white(1.0), 0.1), Color::lerp(fill, Color::white(1.0), 0.18));
        let face = fx.surface(r);
        self.c.fill_rrect(face, face.h / 2.0, f);
        let st = TextStyle::new(12.5).weight(Weight::Semibold).color(text).center();
        match icon {
            Some(i) => {
                let (tw, _) = self.c.measure(label, &st, r.w);
                let total = 14.0 + if label.is_empty() { 0.0 } else { 5.0 + tw };
                let x = r.x + (r.w - total) / 2.0;
                self.c.icon(i, fx.icon(Rect::new(x, r.center().y - 7.0, 14.0, 14.0)), text);
                if !label.is_empty() {
                    self.c.text(label, Rect::new(x + 19.0, r.y, tw + 2.0, r.h), &st.align(Align::Left));
                }
            }
            None => self.c.text(label, r, &st),
        }
        resp
    }

    /// Width a [`Ui::pill`] needs for `label` (and an optional icon).
    pub fn pill_width(&mut self, label: &str, icon: bool, small: bool) -> f32 {
        let (size, isz, pad) = if small { (crate::gfx::ts::FOOTNOTE, 13.0, 12.0) } else { (crate::gfx::ts::BODY, 14.0, 16.0) };
        let tw = if label.is_empty() { 0.0 } else { self.c.measure(label, &TextStyle::new(size).weight(Weight::Semibold), 400.0).0 };
        let iw = if icon { isz + if label.is_empty() { 0.0 } else { 6.0 } } else { 0.0 };
        (2.0 * pad + iw + tw).ceil()
    }

    /// A capsule button from the button system. Height decides the size:
    /// `PILL_SMALL` (28) = 12 pt label / 13 icon, `PILL_REGULAR` (34) = 13 / 14.
    pub fn pill(&mut self, id: WidgetId, r: Rect, label: &str, icon: Option<Icon>, style: PillStyle) -> Resp {
        let (resp, fx) = self.action(id, r);
        let small = r.h <= 30.0;
        let surface = fx.tint(palette::SURFACE, palette::SURFACE_HOVER, palette::SURFACE_PRESSED);
        let (fill, text) = match style {
            PillStyle::Utility => (surface, fx.tint(palette::TEXT_DIM, palette::TEXT, palette::TEXT)),
            PillStyle::Neutral => (surface, palette::TEXT),
            PillStyle::Primary(c) => (fx.tint(c.with_alpha(0.20), c.with_alpha(0.28), c.with_alpha(0.36)), c),
            PillStyle::UtilityAccent(c) => (surface, c),
        };
        let face = fx.surface(r);
        self.c.fill_rrect(face, face.h / 2.0, fill);
        let (size, isz) = if small { (crate::gfx::ts::FOOTNOTE, 13.0) } else { (crate::gfx::ts::BODY, 14.0) };
        let st = TextStyle::new(size).weight(Weight::Semibold).color(text);
        let tw = if label.is_empty() { 0.0 } else { self.c.measure(label, &st, r.w).0 };
        let iw = if icon.is_some() { isz + if label.is_empty() { 0.0 } else { 6.0 } } else { 0.0 };
        let x = r.x + (r.w - iw - tw) / 2.0;
        if let Some(i) = icon {
            self.c.icon(i, fx.icon(Rect::new(x, r.center().y - isz / 2.0, isz, isz)), text);
        }
        if !label.is_empty() {
            self.c.text(label, Rect::new(x + iw, r.y, tw + 2.0, r.h), &st);
        }
        resp
    }

    /// A widget that takes the keyboard without being a text field (the
    /// Script page's reading view): `clicked` focuses it, Esc lets go.
    /// Returns the keys pressed while it has focus.
    pub fn key_focus(&mut self, id: WidgetId, clicked: bool) -> Vec<KeyInput> {
        if clicked && self.input.focused != Some(id) {
            self.input.focused = Some(id);
            self.wants_focus = Some(true);
        }
        if self.input.focused != Some(id) {
            return Vec::new();
        }
        let keys = std::mem::take(&mut self.input.keys);
        if keys.contains(&KeyInput::Escape) {
            self.input.focused = None;
            self.wants_focus = Some(false);
        }
        if !keys.is_empty() {
            self.repaint = true;
        }
        keys
    }

    /// Mouse-wheel notches over `r` (consumed so only one widget scrolls).
    pub fn wheel_in(&mut self, r: Rect) -> f32 {
        if self.hovered(r) && self.input.wheel != 0.0 {
            let w = self.input.wheel;
            self.input.wheel = 0.0;
            w
        } else {
            0.0
        }
    }

    /// Single-line text field. Click to focus, Enter submits, Esc cancels.
    pub fn text_input(&mut self, id: WidgetId, r: Rect, buf: &mut String, placeholder: &str, max_chars: usize) -> TextInputResp {
        self.text_input_styled(id, r, buf, placeholder, max_chars, InputLook::Box)
    }

    /// A list-row style field: no box until hovered/focused, a leading icon in
    /// the same column as list checkboxes (centred at x+18, text at x+36), and
    /// an accent focus ring.
    /// Put the keyboard in a text box without a click (the Search page when
    /// its shortcut opens it).
    pub fn focus_input(&mut self, id: WidgetId, buf: &str) {
        self.input.focused = Some(id);
        self.input.caret = buf.chars().count();
        self.wants_focus = Some(true);
    }

    pub fn text_input_row(&mut self, id: WidgetId, r: Rect, buf: &mut String, placeholder: &str, max_chars: usize, accent: Color, icon: Option<Icon>) -> TextInputResp {
        self.text_input_styled(id, r, buf, placeholder, max_chars, InputLook::Row { accent, icon })
    }

    fn text_input_styled(&mut self, id: WidgetId, r: Rect, buf: &mut String, placeholder: &str, max_chars: usize, look: InputLook) -> TextInputResp {
        let resp = self.interact(id, r, CursorKind::Text);
        let mut out = TextInputResp::default();
        if resp.clicked && self.input.focused != Some(id) {
            self.input.focused = Some(id);
            self.input.caret = buf.chars().count();
            self.wants_focus = Some(true);
        }
        let focused = self.input.focused == Some(id);
        out.focused = focused;
        if focused {
            let keys = std::mem::take(&mut self.input.keys);
            let mut chars: Vec<char> = buf.chars().collect();
            let mut caret = self.input.caret.min(chars.len());
            for k in keys {
                match k {
                    KeyInput::Char(c) if !c.is_control() => {
                        if chars.len() < max_chars {
                            chars.insert(caret, c);
                            caret += 1;
                            out.changed = true;
                        }
                    }
                    KeyInput::Backspace if caret > 0 => {
                        caret -= 1;
                        chars.remove(caret);
                        out.changed = true;
                    }
                    KeyInput::Delete if caret < chars.len() => {
                        chars.remove(caret);
                        out.changed = true;
                    }
                    KeyInput::Left => caret = caret.saturating_sub(1),
                    KeyInput::Right => caret = (caret + 1).min(chars.len()),
                    KeyInput::Home => caret = 0,
                    KeyInput::End | KeyInput::SelectAll => caret = chars.len(),
                    KeyInput::Enter => out.submitted = true,
                    KeyInput::Escape => {
                        out.cancelled = true;
                    }
                    _ => {}
                }
            }
            *buf = chars.into_iter().collect();
            self.input.caret = caret;
            if out.cancelled {
                self.input.focused = None;
                self.wants_focus = Some(false);
            }
            if out.changed || out.submitted || out.cancelled {
                self.repaint = true;
            }
        }
        // Draw.
        let inner = match look {
            InputLook::Box => {
                let bg = if focused { Color::white(0.13) } else if resp.hovered { Color::white(0.1) } else { palette::SURFACE };
                self.c.fill_rrect(r, 9.0, bg);
                if focused {
                    self.c.stroke_rrect(r, 9.0, Color::white(0.28), 1.0);
                }
                r.inset(10.0, 0.0)
            }
            InputLook::Row { accent, icon } => {
                if focused || resp.hovered {
                    self.c.fill_rrect(r, 9.0, if focused { Color::white(0.10) } else { palette::SURFACE });
                }
                if focused {
                    self.c.stroke_rrect(r, 9.0, accent, 1.5);
                }
                if let Some(i) = icon {
                    let col = if buf.is_empty() { palette::TEXT_FAINT } else { accent };
                    self.c.icon(i, Rect::from_center(Point::new(r.x + 18.0, r.center().y), 16.0, 16.0), col);
                }
                Rect::new(r.x + 36.0, r.y, (r.w - 46.0).max(0.0), r.h)
            }
        };
        let st = TextStyle::new(crate::gfx::ts::BODY);
        if buf.is_empty() {
            self.c.text(placeholder, inner, &st.color(palette::TEXT_FAINT));
        } else {
            self.c.text(buf, inner, &st);
        }
        if focused {
            let before: String = buf.chars().take(self.input.caret).collect();
            let (w, _) = if before.is_empty() { (0.0, 0.0) } else { self.c.measure(&before, &st, 10_000.0) };
            let x = (inner.x + w + 0.5).min(inner.right());
            let cy = r.center().y;
            self.c.line(Point::new(x, cy - 8.0), Point::new(x, cy + 8.0), Color::white(0.9), 1.5);
        }
        out
    }

    /// Horizontal progress bar. When `seekable` it can be clicked or dragged:
    /// while held it shows (and reports) the fraction under the pointer, and
    /// the release reports where to seek, even if the pointer slid off the bar.
    pub fn progress_bar(&mut self, id: WidgetId, r: Rect, progress: f32, fill: Color, seekable: bool) -> Scrub {
        self.track(id, r, progress, fill, seekable, false)
    }

    /// Volume and RGB values keep a thumb even when the pointer leaves.
    pub fn slider(&mut self, id: WidgetId, r: Rect, progress: f32, fill: Color, enabled: bool) -> Scrub {
        self.track(id, r, progress, fill, enabled, true)
    }

    fn track(&mut self, id: WidgetId, r: Rect, progress: f32, fill: Color, seekable: bool, slider: bool) -> Scrub {
        let hit = Rect::new(r.x, r.y - 6.0, r.w, r.h + 12.0);
        let (_, fx) = if seekable { self.action(id, hit) } else { Default::default() };
        let (scrub, moved) = if seekable { self.input.scrub(id, r, slider) } else { Default::default() };
        // Follow a moving pointer at display cadence, then park on a still hold.
        self.animating |= moved;
        let touch = fx.depth.max(0.0);
        let thick = r.h + 1.5 * fx.hot + 0.5 * touch;
        let bar = Rect::new(r.x, r.center().y - thick / 2.0, r.w, thick);
        self.c.fill_rrect(bar, thick / 2.0, palette::TRACK);
        let p = scrub.held.or(scrub.released).unwrap_or(progress).clamp(0.0, 1.0);
        if p > 0.0 {
            self.c.fill_rrect(Rect::new(bar.x, bar.y, (bar.w * p).max(thick), bar.h), thick / 2.0, fill);
        }
        if slider || fx.hot > 0.0 || touch > 0.0 {
            let center = Point::new(bar.x + bar.w * p, bar.center().y);
            let radius = 5.0 + fx.hot + 1.2 * touch;
            let alpha = if slider { 1.0 } else { fx.hot.max(touch) };
            self.c.fill_circle(center, radius + 2.0, fill.mul_alpha(0.22 * fx.hot));
            self.c.fill_circle(center, radius, palette::TEXT.mul_alpha(alpha));
            self.c.fill_circle(center, radius - 1.6, fill.mul_alpha(alpha));
        }
        if scrub.released.is_some() {
            self.repaint = true;
        }
        scrub
    }

    /// Release keyboard focus (e.g. after submitting).
    /// Gives the text field `id` the keyboard, its caret after `len`
    /// characters: a field that opens on a click elsewhere (the Stocks
    /// page's search) is ready to type in.
    pub fn focus_text(&mut self, id: WidgetId, len: usize) {
        if self.input.focused != Some(id) {
            self.input.focused = Some(id);
            self.input.caret = len;
            self.wants_focus = Some(true);
        }
    }

    pub fn blur(&mut self) {
        if self.input.focused.is_some() {
            self.input.focused = None;
            self.wants_focus = Some(false);
        }
    }
}
