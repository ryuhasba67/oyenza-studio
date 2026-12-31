//! Drive dock movement from the same presentation clock and spring integrator
//! as the island. Normalized springs use 100 units so they settle subpixel.
use poni_core::spring::Spring;

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    pub presence: Spring,
    pub zoom: Zoom,
    pub hop: f32,
    pub hot: Spring,
    pub press: crate::feedback::Press,
    pub active: Spring,
    pub lift: Spring,
    pub minimized: Spring,
    pub running: Spring,
    pub closing: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            presence: Spring::new(100.0, 860.0, 52.0),
            zoom: Zoom::default(),
            hop: 0.0,
            press: Default::default(),
            hot: Spring::new(0.0, 2300.0, 85.0),
            active: Spring::new(0.0, 1050.0, 60.0),
            lift: Spring::new(0.0, 520.0, 22.0),
            minimized: Spring::new(0.0, 820.0, 48.0),
            running: Spring::new(0.0, 930.0, 50.0),
            closing: false,
        }
    }
}

impl Motion {
    pub fn sync(&mut self, count: usize, minimized: bool, active: bool, animate: bool, entering: bool) {
        let running = count > 0;
        let minimize = running && minimized;
        if animate {
            if entering { self.presence.snap(0.0); }
            if running != (self.running.target > 0.0) {
                self.lift.velocity = if self.hop > 0.0 { 0.0 } else if running { 390.0 } else { -190.0 };
            } else if running && minimize != (self.minimized.target > 0.0) {
                self.lift.velocity = if minimize { -185.0 } else { 310.0 };
            }
        }
        self.closing = false;
        self.presence.set_target(100.0);
        self.running.set_target(if running { 100.0 } else { 0.0 });
        self.minimized.set_target(if minimize { 100.0 } else { 0.0 });
        self.active.set_target(if active && !minimize { 100.0 } else { 0.0 });
        if !animate { self.advance(0.0, false); }
    }

    pub fn close(&mut self) {
        self.closing = true;
        self.presence.set_target(0.0);
        self.active.set_target(0.0);
        self.running.set_target(0.0);
        self.hot.set_target(0.0);
        self.zoom.aim(0.0, false);
        self.hop = 0.0;
    }

    pub fn moving(&self) -> bool {
        self.hop > 0.0 || self.press.moving() || !self.zoom.is_settled() || !self.hot.is_settled() || !self.presence.is_settled()
            || !self.lift.is_settled() || !self.minimized.is_settled()
            || !self.running.is_settled() || !self.active.is_settled()
    }

    pub fn advance(&mut self, dt: f32, watched: bool) {
        self.zoom.advance(dt, watched);
        self.press.advance(dt, watched);
        // Finish the current landing once the first window arrives. Stop on
        // failed launches too, without a timeout thread or polling the app.
        if self.hop > 0.0 {
            let before = (self.hop / 0.66).floor();
            self.hop += dt;
            if !watched || ((self.hop / 0.66).floor() > before
                && (self.running.target > 0.0 || self.hop >= 10.0)) {
                self.hop = 0.0;
            }
        }
        for s in [&mut self.presence, &mut self.hot, &mut self.active,
            &mut self.lift, &mut self.minimized, &mut self.running] {
            if !watched { s.snap(s.target); }
            else if !s.is_settled() { s.step(dt); }
        }
    }
}

// Motion curves and strip geometry adapted from Lucent (MIT, Ayoub-Yone).
// Store signed scale deltas. A second low-pass stage fades in the whole strip.
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Zoom {
    pub value: f32,
    target: f32,
    weight: f32,
    pub over: bool,
}

impl Zoom {
    pub fn aim(&mut self, target: f32, over: bool) {
        self.over = over;
        if over { self.target = target; }
    }

    pub fn is_settled(&self) -> bool {
        let w = if self.over { 1.0 } else { 0.0 };
        self.weight == w && self.value == self.target * w
    }

    fn advance(&mut self, dt: f32, watched: bool) {
        if self.is_settled() { return; }
        let k = if watched { 1.0 - (-18.0 * dt).exp() } else { 1.0 };
        let w = if self.over { 1.0 } else { 0.0 };
        self.weight += (w - self.weight) * k;
        if (w - self.weight).abs() < 0.002 { self.weight = w; }
        let goal = self.target * self.weight;
        self.value = goal;
    }
}

pub(super) fn lens(distance: f32, pitch: f32) -> f32 {
    let d = distance.abs() / pitch.max(1.0);
    if d >= 3.0 { return 0.0; }
    let stops = [0.17, -0.055, -0.03, 0.0];
    let i = d as usize;
    let mix = 0.5 - 0.5 * (std::f32::consts::PI * d.fract()).cos();
    stops[i] + mix * (stops[i+1] - stops[i])
}

// Invert the CSS timing curve just once per moving rail or launching icon.
fn ease(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let cubic = |u: f32, a: f32, b: f32| {
        let v = 1.0 - u;
        u * (3.0 * v * (v*a + u*b) + u*u)
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..15 {
        let u = (lo + hi) * 0.5;
        if cubic(u,x1,x2) < t { lo = u; } else { hi = u; }
    }
    cubic((lo + hi) * 0.5,y1,y2)
}

pub(super) fn bounce(seconds: f32) -> (f32,f32) {
    if seconds <= 0.0 { return (0.0,0.0); }
    let t = (seconds / 0.66).fract();
    if t < 0.42 {
        (14.0 * ease(t/0.42,0.22,0.61,0.36,1.0),0.0)
    } else if t < 0.84 {
        let f = ease((t-0.42)/0.42,0.55,0.0,0.78,0.4);
        (14.0 * (1.0-f),f)
    } else {
        (0.0,1.0-ease((t-0.84)/0.16,0.3,0.7,0.4,1.0))
    }
}

#[derive(Default)]
pub(super) struct Slide {
    pub value: f32,
    pub target: f32,
    from: f32,
    elapsed: f32,
}

impl Slide {
    // A tray click replaces the previous destination. Ease out from the
    // displayed opacity without carrying velocity across a reversal.
    pub fn step_tray(&mut self, dt: f32) {
        if self.is_settled() { return; }
        self.elapsed += dt;
        let distance = (self.target - self.from).abs() * 0.01;
        let duration = 0.110 * distance.sqrt();
        if self.elapsed >= duration { self.snap(self.target); return; }
        let remaining = 1.0 - self.elapsed / duration;
        self.value = self.target + (self.from - self.target) * remaining * remaining;
    }

    pub fn is_settled(&self) -> bool { self.value == self.target }
    pub fn snap(&mut self, target: f32) { self.value = target; self.target = target; }
    pub fn set_target(&mut self, target: f32) {
        if self.target == target { return; }
        self.from = self.value;
        self.elapsed = 0.0;
        self.target = target;
    }
    pub fn step(&mut self, dt: f32) {
        if self.is_settled() { return; }
        self.elapsed += dt;
        let hide = self.target > 0.0;
        // The edge is a pointer target. Bring the buttons back promptly,
        // including when a leave is reversed partway through the slide.
        let t = self.elapsed / if hide { 0.26 } else { 0.24 };
        if t >= 1.0 { self.snap(self.target); return; }
        let k = if hide { ease(t,0.4,0.0,1.0,1.0) } else { ease(t,0.22,1.18,0.36,1.0) };
        self.value = self.from + (self.target-self.from)*k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversible_slide_at_high_refresh() {
        for hz in [60, 120, 144, 240, 360] {
            let mut slide = Slide::default();
            slide.set_target(100.0);
            for _ in 0..hz/12 { slide.step(1.0 / hz as f32); }
            let mid = slide.value;
            assert!(mid > 9.0 && mid < 22.0);
            slide.set_target(0.0);
            assert_eq!(slide.value, mid);
            for _ in 0..hz/4 { slide.step(1.0 / hz as f32); }
            assert_eq!(slide.value, 0.0);
        }
    }

    #[test]
    fn launch_lands_and_stops_even_without_a_window() {
        for hz in [60,144,360] {
            let mut m = Motion::default();
            m.hop = f32::EPSILON;
            for _ in 0..11*hz { m.advance(1.0/hz as f32,true); }
            assert!(!m.moving());
            m.hop = f32::EPSILON;
            m.sync(1,false,true,true,false);
            for _ in 0..hz { m.advance(1.0/hz as f32,true); }
            assert!(!m.moving());
        }
    }

    #[test]
    fn icon_lifecycle_stops_between_events() {
        let mut m = Motion::default();
        for (count, mini) in [(1, false), (1, true), (1, false), (0, false)] {
            m.sync(count, mini, !mini, true, false);
            assert!(m.moving());
            for _ in 0..360 { m.advance(1.0 / 360.0, true); }
            assert!(!m.moving());
            assert_eq!(m.minimized.value > 0.0, mini);
        }
        m.close();
        m.advance(0.0, false);
        assert_eq!(m.presence.value, 0.0);
        assert!(!m.moving());
    }
}
