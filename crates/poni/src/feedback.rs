//! Visual feedback only. Hit boxes and action timing never follow the artwork.
use poni_core::geom::{Color, Rect};
use poni_core::spring::Spring;

#[derive(Clone, Copy, Debug)]
pub struct Press(Spring);

impl Default for Press {
    fn default() -> Self {
        Self(Spring::new(0.0, 2800.0, 55.0))
    }
}

impl Press {
    pub fn set(&mut self, held: bool, clicked: bool, still: bool) {
        let s = &mut self.0;
        let target = if held { 10.0 } else { 0.0 };
        if still {
            s.snap(target);
            return;
        }
        // A tap can start and finish between two refreshes. Give it a short impulse.
        if clicked && !held && s.value < 6.0 {
            s.velocity = s.velocity.max(950.0 * (1.0 - s.value.max(0.0) / 6.0));
        }
        s.set_target(target);
    }

    pub fn moving(self) -> bool { !self.0.is_settled() }

    pub fn advance(&mut self, dt: f32, animate: bool) {
        if !animate { self.0.snap(self.0.target); }
        else if self.moving() { self.0.step(dt); }
    }

    pub fn depth(self) -> f32 { (self.0.value * 0.1).clamp(-0.14, 1.0) }
}

#[derive(Default, Debug)]
pub struct Motion {
    pub id: u64,
    pub seen: bool,
    last: Option<f64>,
    dt: f32,
    knob: Option<f32>,
    hot: f32,
    press: Press,
}

#[derive(Clone, Copy, Default)]
pub struct Feedback {
    pub hot: f32,
    pub depth: f32,
}

impl Motion {
    pub fn sample(&mut self, now: f64, hover: bool, held: bool, click: bool, still: bool) -> Feedback {
        self.seen = true;
        self.dt = match self.last.replace(now) {
            Some(t) if now - t < 0.05 => (now - t).max(0.0) as f32,
            _ => 1.0 / 120.0,
        };
        let target = if hover || held { 1.0 } else { 0.0 };
        if still || (self.hot - target).abs() < 0.01 {
            self.hot = target;
        } else {
            self.hot += (target - self.hot) * (1.0 - (-38.0 * self.dt).exp());
        }
        self.press.set(held, click, still);
        self.press.advance(self.dt, !still);
        Feedback { hot: self.hot, depth: self.press.depth() }
    }

    pub fn moving(&self) -> bool {
        self.press.moving() || (self.hot > 0.0 && self.hot < 1.0)
    }

    pub fn active(&self) -> bool { self.hot > 0.0 || self.moving() || self.sliding() }

    pub fn sliding(&self) -> bool { self.knob.is_some_and(|k| k > 0.0 && k < 1.0) }

    pub fn switch_position(&mut self, target: f32, still: bool) -> f32 {
        let k = self.knob.get_or_insert(target);
        let distance = target - *k;
        if still || distance.abs() < 0.01 {
            *k = target;
        } else {
            *k += distance.clamp(-self.dt * 8.0, self.dt * 8.0);
        }
        *k * *k * (3.0 - 2.0 * *k)
    }
}

impl Feedback {
    pub fn tint(self, rest: Color, hover: Color, pressed: Color) -> Color {
        Color::lerp(Color::lerp(rest, hover, self.hot), pressed, self.depth.max(0.0))
    }

    pub fn icon(self, r: Rect) -> Rect {
        let scale = 1.0 + 0.045 * self.hot - 0.17 * self.depth;
        Rect::from_center(r.center(), r.w * scale, r.h * scale)
    }

    pub fn surface(self, r: Rect) -> Rect {
        r.inset(1.5 * self.depth, self.depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_holds_and_repeated_presses_settle_at_each_refresh_rate() {
        for hz in [60, 120, 144, 240] {
            let mut m = Motion::default();
            let mut peak = 0.0f32;
            for i in 0..hz / 3 {
                let f = m.sample(i as f64 / hz as f64, false, false, i == 0, false);
                peak = peak.max(f.depth);
            }
            assert!(peak > 0.6 && !m.active(), "{hz} Hz peak {peak}, {m:?}");
            for i in 0..hz {
                let held = i > hz / 2 || i % 6 < 3;
                let f = m.sample(1.0 + i as f64 / hz as f64, true, held, i % 6 == 3, false);
                let r = Rect::new(2.0, 8.0, 18.0, 18.0);
                assert_eq!(f.icon(r).center(), r.center());
                assert!((15.0..=19.5).contains(&f.icon(r).w));
            }
            assert!(!m.moving());
            assert_eq!(m.press.depth(), 1.0);
            for i in 0..hz / 3 {
                m.sample(2.0 + i as f64 / hz as f64, false, false, false, false);
            }
            assert!(!m.active());
        }
    }

    #[test]
    fn switch_reverses_from_its_current_position() {
        for hz in [60, 144, 240] {
            let mut m = Motion::default();
            let mut k = 0.0;
            for i in 0..hz / 3 {
                m.sample(i as f64 / hz as f64, true, false, false, false);
                let right = i > 0 && i <= hz / 16;
                let p = m.switch_position(if right { 1.0 } else { 0.0 }, false);
                assert!(if right { p > k } else { p <= k });
                assert!((k - p).abs() < 0.21);
                k = p;
            }
            assert_eq!(k, 0.0);
            assert!(!m.sliding());
        }
    }

    #[test]
    fn reduced_motion_has_no_tail() {
        let mut m = Motion::default();
        assert_eq!(m.sample(0.0, true, true, false, true).depth, 1.0);
        assert!(!m.moving());
        assert_eq!(m.sample(0.01, false, false, true, true).depth, 0.0);
        assert!(!m.active());
    }
}
