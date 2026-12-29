//! Moving pools of light behind the island. Each ellipse fades into the desktop.
use crate::geom::{Color, Point, Rect};
use crate::settings::{AuraColor, GlowWidth, Settings, Theme};

pub struct Aura {
    pub lights: [(Rect, Color); 5],
}

impl Aura {
    pub const REACH: f32 = 44.0;
    pub const RAMP: [(f32, f32); 10] = [
        (0.0, 1.0), (0.07, 0.96), (0.15, 0.84), (0.24, 0.69), (0.36, 0.49),
        (0.50, 0.29), (0.64, 0.14), (0.78, 0.05), (0.90, 0.01), (1.0, 0.0),
    ];

    pub fn new(settings: &Settings, accent: Color, body: Rect, now: f64) -> Self {
        let tones = |c| [Color::lerp(c, Color::black(1.0), 0.18), c, Color::lerp(c, Color::white(1.0), 0.20)];
        let colors = match settings.aura_color {
            AuraColor::Theme => match settings.theme {
                Theme::Kuromi => [accent, Color::hex(0xFF91C4), Color::hex(0x8A4BFF)],
                Theme::Honey => [accent, Color::hex(0xFFDF73), Color::hex(0xE88526)],
                Theme::Sakura => [accent, Color::hex(0xFFE4E6), Color::hex(0xF35976)],
                Theme::Noel => [accent, Color::hex(0xEFF8FF), Color::hex(0x35BCBA)],
                _ => tones(accent),
            },
            AuraColor::Neon => [0xFF284E, 0x2674FF, 0xB639FF].map(Color::hex),
            AuraColor::Sunset => [0xFFEE59, 0xFF8C19, 0xFF3045].map(Color::hex),
            AuraColor::Lagoon => [0x54FFC7, 0x19DFFF, 0x4255FF].map(Color::hex),
            AuraColor::Custom => {
                let [r, g, b] = settings.aura_rgb;
                tones(Color::hex(u32::from_be_bytes([0, r, g, b])))
            }
        };
        // Keep time in f64 until after wrapping, even after days of uptime.
        let t = (now * settings.glow_speed.factor() / 8.0).rem_euclid(1.0) as f32;
        let wave = |x: f32| (x * std::f32::consts::TAU).sin();
        let reach = match settings.glow_width {
            GlowWidth::Thin => 20.0,
            GlowWidth::Normal => 32.0,
            GlowWidth::Bold => Self::REACH,
        };
        // Move the sources, keeping the colours stable so the renderer can reuse its brushes.
        let side = |x, phase, color: Color| {
            let y = body.center().y + wave(t + phase) * body.h.min(reach) * 0.12;
            let rx = reach * (0.86 + 0.12 * wave(t + phase));
            let ry = body.h * 0.5 + reach * 0.72;
            (Rect::from_center(Point::new(x, y), 2.0 * rx, 2.0 * ry), color.mul_alpha(0.76))
        };
        // Limit the sideways drift of the smallest pools so their bright cores still overlap.
        let drift = 0.05 * (reach / 32.0).min(1.0);
        let pool = |i: usize| {
            let phase = t - i as f32 / 3.0;
            let lift = wave(phase * 2.0);
            let u = (i as f32 + 0.5) / 3.0 + drift * wave(phase);
            let center = Point::new(body.x + body.w * u, body.bottom() - 3.0 + 2.0 * lift);
            let rx = body.w * u.min(1.0 - u) + reach;
            let ry = reach * (0.93 + 0.07 * lift);
            (Rect::from_center(center, 2.0 * rx, 2.0 * ry), colors[i].mul_alpha(0.91 + 0.08 * lift))
        };
        Self {
            lights: [side(body.x + 3.0, 0.0, colors[0]), side(body.right() - 3.0, 0.5, colors[2]), pool(0), pool(2), pool(1)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{HONEY_ACCENT, KUROMI_ACCENT};
    use crate::settings::{GlowSpeed, GlowStyle};

    #[test]
    fn backlight_fades_to_clear_and_stays_in_the_paint_margin() {
        assert_eq!(Aura::RAMP.last(), Some(&(1.0, 0.0)));
        assert!(Aura::RAMP.windows(2).all(|v| v[0].0 < v[1].0 && v[0].1 > v[1].1));
        let mut s = Settings::default();
        for (w, h) in [(68.0, 20.0), (208.0, 32.0), (620.0, 420.0)] {
            let body = Rect::new(80.0, 8.0, w, h);
            let room = body.inset(-Aura::REACH, -Aura::REACH);
            for step in 0..96 {
                let mut previous = 0.0;
                for (width, reach) in [(GlowWidth::Thin, 20.0), (GlowWidth::Normal, 32.0), (GlowWidth::Bold, 44.0)] {
                    s.glow_width = width;
                    let a = Aura::new(&s, KUROMI_ACCENT, body, step as f64 / 12.0);
                    for (r, color) in a.lights {
                        assert!(r.x >= room.x - 0.001 && r.right() <= room.right() + 0.001 && r.bottom() <= room.bottom());
                        assert!(body.contains(r.center()) && (0.0..=1.0).contains(&color.a));
                    }
                    // Keep the inner half of each bottom light overlapping its neighbour on the closed notch.
                    if w <= 208.0 {
                        let middle = a.lights[4].0;
                        for (outer, _) in &a.lights[2..4] {
                            assert!((outer.center().x - middle.center().x).abs() < (outer.w + middle.w) * 0.25);
                        }
                    }
                    let spill = a.lights[4].0.bottom() - body.bottom();
                    // The vertical radius ranges from 86% to 100% of the spread.
                    // Each source sits 1 to 5 DIPs above the bottom of the body.
                    assert!(spill > previous && spill >= reach * 0.86 - 5.001 && spill <= reach - 0.999);
                    assert!((body.x - a.lights[2].0.x - reach).abs() < 0.001);
                    previous = spill;
                }
            }
        }
    }

    #[test]
    fn aura_follows_theme_or_the_saved_palette() {
        let mut s: Settings = serde_json::from_str(r#"{"glow":"chase","glow_color":"pink"}"#).unwrap();
        assert_eq!(s.glow, GlowStyle::Chase);
        assert_eq!(s.aura_color, AuraColor::Theme);
        let frame = |s: &Settings, accent, t| Aura::new(s, accent, Rect::new(10.0, 0.0, 208.0, 32.0), t);
        let colors = |s: &Settings, accent| frame(s, accent, 0.0).lights;
        let purple = colors(&s, KUROMI_ACCENT);
        assert_ne!(purple, colors(&s, HONEY_ACCENT));
        s.glow = GlowStyle::Aura;
        s.aura_color = AuraColor::Custom;
        s.aura_rgb = [195, 152, 255];
        assert_eq!(purple, colors(&s, HONEY_ACCENT));
        let saved = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), s);
        assert!(serde_json::from_str::<Settings>(r#"{"aura_rgb":[256,0,0]}"#).is_err());
        for preset in [AuraColor::Neon, AuraColor::Sunset, AuraColor::Lagoon] {
            s.aura_color = preset;
            assert_eq!(colors(&s, HONEY_ACCENT), colors(&s, KUROMI_ACCENT));
            assert_ne!(colors(&s, HONEY_ACCENT), purple);
        }
        let normal = frame(&s, HONEY_ACCENT, 1.0);
        s.glow_speed = GlowSpeed::Slow;
        assert_eq!(normal.lights, frame(&s, HONEY_ACCENT, 2.0).lights);
        assert_eq!(normal.lights, frame(&s, HONEY_ACCENT, 86402.0).lights);
        assert_ne!(normal.lights, frame(&s, HONEY_ACCENT, 0.0).lights);
    }
}
