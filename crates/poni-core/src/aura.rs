//! The same moving band of light for Direct2D and Core Graphics.
use crate::geom::{Color, Point, Rect};
use crate::settings::{AuraColor, GlowWidth, Settings, Theme};

pub struct Aura {
    pub start: Point,
    pub end: Point,
    pub stops: [(f32, Color); 13],
    pub layers: [(f32, f32); 15],
}

impl Aura {
    /// Maximum spread in DIPs, independent of the pointer hit area.
    pub const REACH: f32 = 30.0;

    pub fn new(settings: &Settings, accent: Color, body: Rect, now: f64) -> Self {
        let tones = |c| [c, Color::lerp(c, Color::white(1.0), 0.52), Color::lerp(c, Color::black(1.0), 0.43)];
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
        let stops = std::array::from_fn(|i| {
            let x = i as f32 / 12.0;
            let phase = (x - t + 0.055 * wave(x + t)).rem_euclid(1.0) * 3.0;
            let j = phase.floor() as usize;
            let u = phase.fract();
            let shade = Color::lerp(colors[j % 3], colors[(j + 1) % 3], u * u * (3.0 - 2.0 * u));
            // A pearl highlight moves against the colour bands.
            let gleam = (0.5 + 0.5 * wave(2.0 * x + t)).powi(6);
            (x, Color::lerp(shade, Color::white(1.0), 0.38 * gleam))
        });
        let tilt = body.h.min(body.w * 0.28) * (0.5 + 0.35 * wave(t));
        let w = settings.glow_width.px();
        let reach = match settings.glow_width {
            GlowWidth::Thin => 18.0,
            GlowWidth::Normal => 24.0,
            GlowWidth::Bold => Self::REACH,
        } * (0.94 + 0.06 * wave(2.0 * t));
        // Sample most densely at the bright rim. The outermost stroke fades to 1/255.
        let layers = std::array::from_fn(|i| {
            if i == 14 {
                return (1.5 * w, 0.98);
            }
            let x = (14 - i) as f32 / 14.0;
            let distance = w + (reach - w) * x * (0.50 + 0.50 * x);
            (2.0 * distance, 0.004 + 0.17 * (1.0 - x).powi(3))
        });
        Self {
            start: Point::new(body.x, body.center().y - tilt),
            end: Point::new(body.right(), body.center().y + tilt),
            stops,
            layers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{HONEY_ACCENT, KUROMI_ACCENT};
    use crate::settings::{GlowSpeed, GlowStyle};

    #[test]
    fn halo_fades_out_and_fits_the_visual_margin_at_every_width() {
        let mut s = Settings::default();
        let body = Rect::new(20.0, 0.0, 208.0, 32.0);
        for step in 0..96 {
            let mut previous = 0.0;
            for width in [GlowWidth::Thin, GlowWidth::Normal, GlowWidth::Bold] {
                s.glow_width = width;
                let a = Aura::new(&s, KUROMI_ACCENT, body, step as f64 / 12.0);
                let reach = a.layers[0].0 / 2.0;
                assert!(reach > previous && reach <= Aura::REACH && reach > 15.0);
                assert!(a.layers.windows(2).all(|v| v[0].0 > v[1].0 && v[0].1 < v[1].1));
                previous = reach;
            }
        }
    }

    #[test]
    fn aura_follows_theme_or_the_saved_palette() {
        let mut s: Settings = serde_json::from_str(r#"{"glow":"chase","glow_color":"pink"}"#).unwrap();
        assert_eq!(s.glow, GlowStyle::Chase);
        assert_eq!(s.aura_color, AuraColor::Theme);
        let frame = |s: &Settings, accent, t| Aura::new(s, accent, Rect::new(10.0, 0.0, 208.0, 32.0), t);
        let colors = |s: &Settings, accent| frame(s, accent, 0.0).stops;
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
        assert_eq!(normal.stops, frame(&s, HONEY_ACCENT, 2.0).stops);
        assert_eq!(normal.stops, frame(&s, HONEY_ACCENT, 86402.0).stops);
        assert_ne!(normal.stops, frame(&s, HONEY_ACCENT, 0.0).stops);
    }
}
