//! Seasonal details use the island's animation clock. The dock only decorates
//! its existing rim, so a stationary taskbar doesn't need an animation timer.
use crate::gfx::Canvas;
use poni_core::geom::{Color, Point, Rect};
use poni_core::look::{HONEY_ACCENT, KUROMI_ACCENT};
use poni_core::settings::Theme;
use poni_core::svgpath::Seg;
use poni_core::svgpath::Seg::{Close, CubicTo, LineTo, MoveTo};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Season {
    None,
    Snow,
    Blossom,
    Hearts,
    Honeycomb,
}

impl Season {
    pub fn menu_warning(self, light: bool) -> Color {
        Color::hex(match self {
            Self::Snow => 0xFF797D,
            Self::Blossom => 0xFFD18A,
            Self::Hearts => 0xFF91B9,
            Self::Honeycomb => 0xF88F7E,
            Self::None if light => 0xA52539,
            Self::None => 0xFF9097,
        })
    }

    pub fn of(theme: Theme) -> Self {
        match theme {
            Theme::Noel => Self::Snow,
            Theme::Sakura => Self::Blossom,
            Theme::Kuromi => Self::Hearts,
            Theme::Honey => Self::Honeycomb,
            _ => Self::None,
        }
    }

    pub fn fall(self, c: &mut Canvas, body: Rect, radius: f32, now: f64) {
        match self {
            Self::None => {}
            Self::Snow => flakes(body, radius, now, |p, r, a| c.fill_circle(p, r, Color::white(a))),
            Self::Blossom => drift(body, radius, now, [ROSE, PEARL, BLUSH], |p, r, angle, color| {
                c.path(&petal(p, r, angle), Some(color), None);
            }),
            Self::Hearts => drift(body, radius, now, [PINK, LILAC, KUROMI_ACCENT], |p, r, angle, color| {
                heart(c, p, r, angle.sin() * 0.4, color.mul_alpha(0.68));
            }),
            Self::Honeycomb => drift(body, radius, now, [HONEY_ACCENT, WAX, GOLD], |p, r, _, color| {
                comb(c, p, r * 0.8, color.mul_alpha(0.68));
            }),
        }
    }

    pub fn cap(self, c: &mut Canvas, rail: Rect, radius: f32, edge: impl Fn(f32) -> f32) {
        match self {
            Self::None => {}
            Self::Snow => snow_cap(c, rail, radius, edge),
            Self::Blossom => blossom_cap(c, rail, radius, edge),
            Self::Hearts | Self::Honeycomb => {
                let k = (rail.h / 32.0).clamp(0.45, 1.0);
                let inset = rail.y < 7.0 * k;
                let r = if inset { 2.8 * k } else { 4.0 * k };
                let ornaments = rim_positions(rail, radius);
                for (x, tilt) in ornaments.into_iter().flatten() {
                    let y = edge(x);
                    // Only the thin inner rim is available against the top of the screen.
                    if self == Self::Hearts {
                        let scale = k.min((y + 7.0 * k) / 21.0);
                        let p = Point::new(x, (y - 5.5 * scale).max(10.5 * scale));
                        winged_skull(c, p, scale, tilt * 0.55, rail.w >= 46.0 * scale);
                    } else {
                        let scale = k.min((y + 9.0 * k) / 20.0);
                        hive(c, Point::new(x, (y - 4.0 * scale).max(10.5 * scale)), scale, tilt);
                    }
                }
                let clearance = match self {
                    Self::Hearts if inset => 16.0 * k,
                    Self::Hearts => 25.0 * k,
                    _ => 3.6 * r,
                };
                let mut x = rail.x + radius + r;
                let mut i = 0;
                while x + r < rail.right() - radius {
                    let slot = i % 6;
                    let center = x;
                    x += [12.0, 13.0, 9.0, 10.0, 19.0, 16.0][slot] * k;
                    i += 1;
                    if ornaments.iter().flatten().any(|(cx, _)| (center - cx).abs() < clearance) {
                        continue;
                    }
                    let p = Point::new(center, edge(center) + if inset { r * 1.2 } else { 0.0 });
                    match (self, slot) {
                        (Self::Hearts, 0) => {
                            let (x, y) = (p.x, p.y + if inset { r * 0.15 } else { -r * 0.45 });
                            c.path(&[
                                MoveTo(x, y - 1.3 * r), CubicTo(x, y - 0.4*r, x + 0.3*r, y, x + r, y),
                                CubicTo(x + 0.3*r, y, x, y + 0.4*r, x, y + 1.3*r),
                                CubicTo(x, y + 0.4*r, x - 0.3*r, y, x - r, y),
                                CubicTo(x - 0.3*r, y, x, y - 0.4*r, x, y - 1.3*r), Close,
                            ], Some(LILAC), None);
                        }
                        (Self::Hearts, 1 | 4) => c.fill_circle(p, r * 0.38, LILAC),
                        (Self::Hearts, 2) => heart(c, p, r, -0.3, PINK),
                        (Self::Hearts, _) => heart(c, p, r, 0.3, KUROMI_ACCENT),
                        (_, 1 | 4) => c.fill_circle(p, r * 0.38, WAX),
                        (_, 2) => {
                            comb(c, p, r, HONEY_ACCENT);
                            comb(c, p, r * 0.58, STRIPE);
                        }
                        (_, 0) => comb(c, p, r, HONEY_ACCENT),
                        _ => comb(c, p, r, GOLD),
                    }
                }
            }
        }
    }
}

fn flakes(body: Rect, radius: f32, now: f64, mut paint: impl FnMut(Point, f32, f32)) {
    if body.h < 10.0 || body.w < 24.0 {
        return;
    }
    let n = (body.w / 12.0).round().clamp(8.0, 32.0) as usize;
    for i in 0..n {
        // Stagger depth and entry time independently of the horizontal lanes.
        let depth = ((i * 7 + 3) % 11) as f32 / 10.0;
        let phase = i as f64 * 2.4;
        let t = (now * (0.15 + 0.13 * depth as f64) + i as f64 * 0.618).fract() as f32;
        let size = 0.68 + 0.78 * depth;
        let sway = (now * 0.93 + phase).sin() as f32 * 0.42;
        let u = (i as f32 + 0.5 + sway) / n as f32;
        // Fade before the rounded corners and keep even the largest flake inside.
        let inset = 2.0 + radius * t * t;
        let x = body.x + inset + (body.w - 2.0 * inset) * u;
        let y = body.y + 2.0 + (body.h - 4.0) * t;
        let fade = (t.min(1.0 - t) * 6.0).min(1.0);
        paint(Point::new(x, y), size, fade * (0.32 + 0.46 * depth));
    }
}

const ROSE: Color = poni_core::look::SAKURA_ACCENT;
const BLUSH: Color = Color::hex(0xFFC0CE);
const PEARL: Color = Color::hex(0xFFE4E6);

// The pointed base and cleft at the wide end remain distinct at small sizes.
fn petal(p: Point, r: f32, angle: f32) -> [Seg; 4] {
    let (s, c) = angle.sin_cos();
    let xy = |x: f32, y: f32| (p.x + r * (x * c - y * s), p.y + r * (x * s + y * c));
    let curve = |(a,b), (d,e), (x,y)| CubicTo(a,b,d,e,x,y);
    let (x, y) = xy(0.0, 1.0);
    [
        MoveTo(x, y),
        curve(xy(-0.96, 0.18), xy(-0.75, -1.52), xy(0.0, -0.66)),
        curve(xy(0.75, -1.52), xy(0.96, 0.18), xy(0.0, 1.0)),
        Close,
    ]
}

fn drift(body: Rect, radius: f32, now: f64, colors: [Color; 3], mut paint: impl FnMut(Point, f32, f32, Color)) {
    if body.h < 10.0 || body.w < 24.0 {
        return;
    }
    let count = (body.w / 16.0).round().clamp(4.0, 24.0) as usize;
    for i in 0..count {
        let depth = ((i * 7 + 4) % 11) as f32 / 10.0;
        let t = (now * (0.22 + 0.12 * depth as f64) + i as f64 * 0.618 + 0.15).rem_euclid(1.0) as f32;
        let phase = (now * 1.75 + i as f64 * 2.4).rem_euclid(std::f64::consts::TAU) as f32;
        let (sway, roll) = phase.sin_cos();
        let r = (2.2 + depth * 1.45) * (body.h / 26.0).min(1.0);
        let pad = r + 0.8;
        let inset = (pad + radius * t * t).min(body.w * 0.5);
        let u = (i as f32 + 0.5 + 0.43 * sway) / count as f32;
        let p = Point::new(body.x + inset + (body.w - 2.0 * inset) * u, body.y + pad + (body.h - 2.0 * pad) * t);
        let fade = (t.min(1.0 - t) * 7.0).min(1.0);
        let color = colors[i % 3].with_alpha((0.62 + 0.32 * depth) * fade);
        paint(p, r, 1.2 * roll + i as f32 * 1.8, color);
    }
}

const PINK: Color = Color::hex(0xFF91C4);
const LILAC: Color = Color::hex(0xEBD7FF);
const VELVET: Color = Color::hex(0x281838);
const GOLD: Color = Color::hex(0xFFCC49);
const WAX: Color = Color::hex(0xFFE7AA);
const STRIPE: Color = Color::hex(0x35212B);

fn heart(c: &mut Canvas, p: Point, r: f32, angle: f32, color: Color) {
    let (sin, cos) = angle.sin_cos();
    let xy = |x: f32, y: f32| (p.x + r * (x * cos - y * sin), p.y + r * (x * sin + y * cos));
    let curve = |(a,b), (d,e), (x,y)| CubicTo(a,b,d,e,x,y);
    let (x, y) = xy(0.0, 0.9);
    c.path(&[
        MoveTo(x, y),
        curve(xy(-0.3, 0.6), xy(-0.95, 0.2), xy(-0.95, -0.3)),
        curve(xy(-0.95, -0.9), xy(-0.3, -1.0), xy(0.0, -0.52)),
        curve(xy(0.3, -1.0), xy(0.95, -0.9), xy(0.95, -0.3)),
        curve(xy(0.95, 0.2), xy(0.3, 0.6), xy(0.0, 0.9)),
        Close,
    ], Some(color), None);
}

fn skull(c: &mut Canvas, p: Point, r: f32) {
    c.fill_circle(p, r, PINK);
    for s in [-1.0, 1.0] {
        c.fill_circle(Point::new(p.x + s * r * 0.28, p.y + r * 0.83), r * 0.32, PINK);
        c.fill_circle(Point::new(p.x + s * r * 0.40, p.y), r * 0.25, VELVET);
    }
}

fn rim_positions(rail: Rect, radius: f32) -> [Option<(f32, f32)>; 2] {
    let span = rail.w - 2.0 * radius;
    let mid = rail.center().x;
    if span >= 200.0 {
        [Some((mid - span * 0.27, -0.32)), Some((mid + span * 0.27, 0.39))]
    } else if rail.w >= 28.0 {
        [Some((mid, -0.32)), None]
    } else {
        [None; 2]
    }
}

fn winged_skull(c: &mut Canvas, p: Point, k: f32, tilt: f32, wings: bool) {
    let (s, co) = tilt.sin_cos();
    let at = |x: f32, y: f32| Point::new(p.x + k * (x * co - y * s), p.y + k * (x * s + y * co));
    let start = |a: Point| MoveTo(a.x, a.y);
    let curve = |a: Point, b: Point, d: Point| CubicTo(a.x, a.y, b.x, b.y, d.x, d.y);
    if wings {
        // Keep the wing tips level while the skull tilts with its neighbour.
        for side in [-1.0, 1.0] {
            let w = |x: f32, y: f32| Point::new(p.x + side * k * x, p.y + k * y);
            c.path(&[
                start(w(6.0, 0.0)),
                curve(w(10.0, -5.0), w(14.0, -5.5), w(20.0, -6.0)),
                curve(w(17.5, -3.0), w(17.5, -1.0), w(18.0, 1.0)),
                curve(w(15.5, 0.0), w(13.7, 1.2), w(13.0, 4.2)),
                curve(w(11.5, 2.7), w(9.0, 3.5), w(7.0, 6.5)), Close,
            ], Some(VELVET), Some((KUROMI_ACCENT, 1.2 * k)));
        }
    }
    // Three scalloped teeth share one outline so the small version stays legible.
    c.path(&[
        start(at(0.0, -9.0)),
        curve(at(12.8, -9.0), at(13.1, 3.5), at(5.7, 5.0)),
        curve(at(5.9, 9.4), at(2.7, 9.6), at(1.9, 7.1)),
        curve(at(1.7, 10.5), at(-1.7, 10.5), at(-1.9, 7.1)),
        curve(at(-2.7, 9.6), at(-5.9, 9.4), at(-5.7, 5.0)),
        curve(at(-13.1, 3.5), at(-12.8, -9.0), at(0.0, -9.0)), Close,
    ], Some(PINK), Some((VELVET, 1.25 * k)));
    for x in [-3.85, 3.85] {
        c.fill_circle(at(x, -0.9), 2.55 * k, VELVET);
    }
    if k > 0.55 {
        c.path(&[start(at(-6.2, -5.0)), curve(at(-5.1, -6.4), at(-3.8, -6.9), at(-2.0, -7.1))],
            None, Some((Color::hex(0xFFDEE9), 1.15 * k)));
        heart(c, at(0.0, 3.1), 1.45 * k, tilt, VELVET);
    }
}

fn hive(c: &mut Canvas, p: Point, k: f32, tilt: f32) {
    let (s, co) = tilt.sin_cos();
    let at = |x: f32, y: f32| Point::new(p.x + k * (x * co - y * s), p.y + k * (x * s + y * co));
    let curve = |a: Point, b: Point, d: Point| CubicTo(a.x, a.y, b.x, b.y, d.x, d.y);
    // Overlapping coils of straw, lit from the upper left.
    for (y, w, color) in [
        (5.7, 7.9, 0xDF8123), (2.2, 9.0, 0xFFA329), (-1.3, 8.0, 0xFFBD34),
        (-4.7, 6.3, 0xFFD256), (-7.5, 3.7, 0xFFE592),
    ] {
        let left = at(-w, y);
        let right = at(w, y);
        c.path(&[
            MoveTo(left.x, left.y),
            curve(at(-w, y - 3.6), at(w, y - 3.6), right),
            curve(at(w, y + 3.6), at(-w, y + 3.6), left),
            Close,
        ], Some(Color::hex(color)), Some((Color::hex(0x8D471C), 0.85 * k)));
    }
    c.fill_circle(at(0.4, 3.0), 3.05 * k, WAX);
    c.fill_circle(at(0.4, 3.2), 2.4 * k, STRIPE);
    c.fill_circle(at(-4.6, -1.6), 1.0 * k, WAX);
}

fn comb(c: &mut Canvas, p: Point, r: f32, color: Color) {
    let (x, y, dx) = (p.x, p.y, r * 0.866);
    c.path(&[
        MoveTo(x, y - r), LineTo(x + dx, y - r * 0.5), LineTo(x + dx, y + r * 0.5),
        LineTo(x, y + r), LineTo(x - dx, y + r * 0.5), LineTo(x - dx, y - r * 0.5), Close,
    ], Some(color), None);
}

pub fn bow(c: &mut Canvas, map: impl Fn(f64, f64) -> Point, k: f32) {
    let center = map(-20.0, -42.0);
    let curve = |a: Point, b: Point, p: Point| CubicTo(a.x, a.y, b.x, b.y, p.x, p.y);
    for s in [-1.0, 1.0] {
        let at = |x, y| map(-20.0 + s * x + 0.28 * y, -42.0 + y - 0.28 * s * x);
        c.path(&[
            MoveTo(center.x, center.y),
            curve(at(33.0, -30.0), at(34.0, -17.0), at(32.0, 0.0)),
            curve(at(34.0, 17.0), at(33.0, 30.0), center),
            Close,
        ], Some(VELVET), Some((KUROMI_ACCENT, 4.5 * k)));
        c.fill_circle(at(23.0, 0.0), 5.0 * k, KUROMI_ACCENT);
    }
    skull(c, center, 14.5 * k);
}

pub fn bee(c: &mut Canvas, map: impl Fn(f64, f64) -> Point, k: f32) {
    let start = |p: Point| MoveTo(p.x, p.y);
    let line = |p: Point| LineTo(p.x, p.y);
    let curve = |a: Point, b: Point, p: Point| CubicTo(a.x, a.y, b.x, b.y, p.x, p.y);
    for s in [-1.0, 1.0] {
        let at = |x, y| map(s * x, y);
        c.path(&[
            start(at(46.0, -18.0)),
            curve(at(78.0, -56.0), at(86.0, -9.0), at(51.0, -4.0)),
            curve(at(77.0, -11.0), at(73.0, 19.0), at(51.0, 11.0)),
            Close,
        ], Some(Color::hex(0xD9F6FF)), None);
        c.fill_circle(at(34.0, 10.0), 6.5 * k, Color::hex(0xFF91A2));
        c.path(&[start(at(10.0, -47.0)), line(at(22.0, -79.0))], None, Some((WAX, 5.0 * k)));
        c.fill_circle(at(22.0, -79.0), 8.5 * k, GOLD);
        c.fill_circle(at(22.0, -82.0), 3.0 * k, WAX);
        // The hood's ears sit outside its striped crown.
        c.path(&[
            start(at(19.0, -47.0)),
            curve(at(42.0, -76.0), at(45.0, -72.0), at(45.0, -24.0)),
            Close,
        ], Some(GOLD), Some((STRIPE, 4.0 * k)));
        c.fill_circle(at(36.5, -51.0), 5.0 * k, STRIPE);
    }
    let band = [
        start(map(-45.0, -23.0)),
        curve(map(-44.0, -78.0), map(44.0, -78.0), map(45.0, -23.0)),
        curve(map(24.0, -33.0), map(-24.0, -33.0), map(-45.0, -23.0)),
        Close,
    ];
    c.path(&band, Some(GOLD), Some((STRIPE, 4.0 * k)));
    c.path(&[
        start(map(-39.0, -38.0)),
        curve(map(-22.0, -50.0), map(22.0, -50.0), map(39.0, -38.0)),
    ], None, Some((STRIPE, 10.0 * k)));
}

fn blossom(c: &mut Canvas, center: Point, size: f32, angle: f32, color: Color) {
    let mut path = [Close; 20];
    for j in 0..5 {
        let a = j as f32 * std::f32::consts::TAU / 5.0 + angle;
        let (s, co) = a.sin_cos();
        let p = Point::new(center.x + s * 3.5 * size, center.y - co * 3.5 * size);
        path[j*4..j*4+4].copy_from_slice(&petal(p, 3.6 * size, a));
    }
    c.path(&path, Some(color), None);
    c.fill_circle(center, size * 2.1, Color::hex(0xF35976));
    c.fill_circle(center, size, Color::hex(0xFFE1A9));
}

pub fn sprig(c: &mut Canvas, map: impl Fn(f64, f64) -> Point, k: f32) {
    let a = map(-37.0, -29.0);
    let b = map(-22.0, -54.0);
    let d = map(-8.0, -57.0);
    c.path(&[MoveTo(a.x, a.y), Seg::QuadTo(b.x, b.y, d.x, d.y)], None, Some((Color::hex(0xB55450), 4.0 * k)));
    c.path(&petal(map(-25.0, -57.0), 14.0 * k, -0.36), Some(Color::hex(0x95D5A4)), None);
    c.fill_circle(d, k * 9.5, ROSE);
    c.fill_circle(map(-10.0, -60.0), k * 4.5, PEARL);
    blossom(c, map(-35.0, -37.0), k * 3.45, 0.24, PEARL);
}

fn blossom_cap(c: &mut Canvas, rail: Rect, radius: f32, edge: impl Fn(f32) -> f32) {
    let k = (rail.h / 32.0).clamp(0.45, 1.0);
    let left = rail.x + radius;
    let right = rail.right() - radius;
    let inset = rail.y < 9.0 * k;
    let y = |x| edge(x) + if inset { 3.0 * k } else { -0.4 * k };
    // A scattering of fallen petals, with a five-petal flower every few groups.
    let mut x = left + 2.0 * k;
    let mut i = 0;
    while x < right - 2.0 * k {
        let size = if inset { 0.62 * k } else { k };
        if i % 6 == 1 {
            let center = Point::new(x, y(x) - size * 1.5);
            blossom(c, center, size, 0.13 * i as f32, if i % 12 == 1 { PEARL } else { BLUSH });
        } else {
            let angle = [1.15, 0.0, -1.02, 1.83, -1.4, 0.91][i % 6];
            let color = [BLUSH, ROSE, ROSE, PEARL, BLUSH, ROSE][i % 6];
            c.path(&petal(Point::new(x, y(x)), size * 4.1, angle), Some(color), None);
        }
        x += [10.0, 10.0, 19.0, 8.0, 22.0, 14.0, 16.0][i % 7] * k;
        i += 1;
    }
}

/// Follow the same moving edge as the dock, including its hover magnification.
/// A rail flush against the top of the display gets a thinner, inset cap.
fn snow_cap(c: &mut Canvas, rail: Rect, radius: f32, edge: impl Fn(f32) -> f32) {
    let scale = (rail.h / 32.0).clamp(0.45, 1.0);
    let left = rail.x + radius;
    let right = rail.right() - radius;
    if right <= left {
        return;
    }
    let inset = rail.y < 6.0 * scale;
    let base = |x| edge(x) + if inset { 3.0 * scale } else { 1.0 * scale };
    let steps = ((right - left) / 12.0).ceil().clamp(1.0, 256.0) as usize;
    let dx = (right - left) / steps as f32;
    let snow = Color::hex(0xEFF8FF);
    let mut path = [Close; 518];
    let tip = radius * 0.82;
    let lip = 3.0 * scale;
    path[0] = MoveTo(left - tip, base(left) + lip);
    let top = |x: f32| {
        let d = (x - left) / scale;
        let depth = 5.0 + 1.65 * (d * 0.035).sin() + 0.7 * (d * 0.081).sin();
        base(x) - if inset { depth * 0.40 } else { depth } * scale
    };
    path[1] = CubicTo(left - tip * 0.8, top(left), left - tip * 0.5, top(left), left, top(left));
    for i in 0..steps {
        let a = left + i as f32 * dx;
        let b = a + dx;
        let third = dx / 3.0;
        path[2 + i] = CubicTo(a + third, top(a + third), b - third, top(b - third), b, top(b));
        path[4 + 2 * steps - i] = CubicTo(b - third, base(b - third), a + third, base(a + third), a, base(a));
    }
    path[2 + steps] = CubicTo(right + tip * 0.55, top(right), right + tip * 0.88, top(right), right + tip, base(right) + lip);
    path[3 + steps] = CubicTo(right + tip * 0.75, base(right) + lip * 0.4, right + tip * 0.4, base(right), right, base(right));
    path[4 + 2 * steps] = CubicTo(left - tip * 0.4, base(left), left - tip * 0.75, base(left) + lip * 0.4, left - tip, base(left) + lip);
    c.path(&path[..=5 + 2 * steps], Some(snow), None);
    if !inset {
        // Small heaps at irregular intervals, merging into the long drifts.
        let mut x = left + 29.0 * scale;
        let mut i = 0;
        while x < right - 8.0 * scale {
            let r = [3.6, 5.8, 3.1, 7.2, 4.6][i % 5] * scale;
            // Leave only the dome above the drift, as if a flake settled there.
            c.clip(Rect::new(x - r, top(x) - r, r * 2.0, r + scale));
            c.fill_circle(Point::new(x, top(x) - 0.12 * r), r, snow);
            c.unclip();
            x += [124.0, 183.0, 73.0, 228.0][i % 4] * scale;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rim_ornaments_fit_short_and_wide_docks() {
        for (width, count) in [(26.0, 0), (32.0, 1), (160.0, 1), (240.0, 2), (1400.0, 2)] {
            let rail = Rect::new(31.0, 0.0, width, 40.0);
            let slots = rim_positions(rail, 20.0);
            assert_eq!(slots.iter().flatten().count(), count);
            let half = if width < 46.0 { 11.0 } else { 21.0 };
            for (x, _) in slots.into_iter().flatten() {
                assert!(x - half >= rail.x && x + half <= rail.right());
            }
        }
    }

    #[test]
    fn new_themes_have_decorations_and_distinct_warning_colours() {
        for (theme, season) in [(Theme::Kuromi, Season::Hearts), (Theme::Honey, Season::Honeycomb)] {
            assert!(Season::of(theme) == season);
            assert_ne!(Some(season.menu_warning(false)), poni_core::look::of(theme).accent);
        }
    }

    #[test]
    fn drifting_shapes_are_visible_and_fall_inside_the_notch() {
        for (w, h, radius) in [(68.0, 20.0, 9.0), (118.0, 30.0, 14.0), (208.0, 32.0, 16.0)] {
            let body = Rect::new(40.0, 0.0, w, h);
            for i in 0..120 {
                let mut visible = 0;
                let mut first = None;
                let now = i as f64 * 0.1;
                drift(body, radius, now, [ROSE, PEARL, BLUSH], |p, r, _, color| {
                    assert!(p.x - r >= body.x && p.x + r <= body.right());
                    assert!(p.y - r >= body.y && p.y + r <= body.bottom());
                    assert!((0.0..=1.0).contains(&color.a));
                    if color.a > 0.5 { visible += 1; }
                    first.get_or_insert(p.y);
                });
                assert!(visible >= 1);
                if i == 0 {
                    let mut next = None;
                    drift(body, radius, now + 1.0, [ROSE, PEARL, BLUSH], |p, _, _, _| { next.get_or_insert(p.y); });
                    assert!(next.unwrap() - first.unwrap() > h * 0.15);
                }
            }
        }
    }

    #[test]
    fn snowfall_moves_and_stays_inside_the_notch() {
        for (w, h, radius) in [(68.0, 20.0, 9.0), (118.0, 30.0, 14.0), (208.0, 32.0, 16.0)] {
            let body = Rect::new(40.0, 0.0, w, h);
            let sample = |time| {
                let mut points = Vec::new();
                flakes(body, radius, time, |p, r, alpha| {
                    assert!(p.x - r >= body.x && p.x + r <= body.right());
                    assert!(p.y - r >= body.y && p.y + r <= body.bottom());
                    assert!((0.0..=1.0).contains(&alpha));
                    points.push(p.y);
                });
                points
            };
            assert_ne!(sample(0.0), sample(0.25));
            assert!(sample(12000.1).len() >= 8);
        }
    }
}
