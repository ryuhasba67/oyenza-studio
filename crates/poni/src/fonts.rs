//! Private app fonts from google/fonts (OFL notices in res/fonts).
use std::cell::Cell;

pub const FAMILIES: &[(&str, &[&[u8]])] = &[
    ("Theme", &[]),
    ("System", &[]),
    (
        "Outfit",
        &[
            include_bytes!("../res/fonts/Outfit-Regular.ttf"),
            include_bytes!("../res/fonts/Outfit-Medium.ttf"),
            include_bytes!("../res/fonts/Outfit-SemiBold.ttf"),
            include_bytes!("../res/fonts/Outfit-Bold.ttf"),
        ],
    ),
    ("Itim", &[include_bytes!("../res/fonts/Itim-Regular.ttf")]),
    ("Mali", &[include_bytes!("../res/fonts/Mali-Regular.ttf"), include_bytes!("../res/fonts/Mali-Bold.ttf")]),
    ("Pangolin", &[include_bytes!("../res/fonts/Pangolin-Regular.ttf")]),
    ("Bellota", &[include_bytes!("../res/fonts/Bellota-Regular.ttf"), include_bytes!("../res/fonts/Bellota-Bold.ttf")]),
    ("Patrick Hand", &[include_bytes!("../res/fonts/PatrickHand-Regular.ttf")]),
    ("Dancing Script", &[include_bytes!("../res/fonts/DancingScript[wght].ttf")]),
    ("Pacifico", &[include_bytes!("../res/fonts/Pacifico-Regular.ttf")]),
];

// The island, Settings, dock and flyouts share one UI thread but own separate renderers.
thread_local! {
    static SELECTED: Cell<&'static str> = const { Cell::new("Theme") };
}

pub fn choice(name: &str, step: i32) -> &'static str {
    let i = FAMILIES.iter().position(|f| f.0 == name).unwrap_or(0);
    FAMILIES[(i as i32 + step).rem_euclid(FAMILIES.len() as i32) as usize].0
}

pub fn select(name: &str) {
    SELECTED.set(choice(name, 0));
}

pub fn current(theme: Option<&'static str>) -> Option<&'static str> {
    match SELECTED.get() {
        "Theme" => theme,
        "System" => None,
        name => Some(name),
    }
}

pub fn files(name: &str) -> &'static [&'static [u8]] {
    FAMILIES.iter().find(|f| f.0 == name).map_or(&[], |f| f.1)
}

// Pacifico has a 1.76 em line box and long descenders. Centre its ink in compact rows.
pub fn spacing(name: Option<&str>, line: f32, size: f32) -> Option<(f32, f32)> {
    if name == Some("Pacifico") {
        let height = if line > 0.0 { line } else { 1.35 };
        Some((height * size, (height * 0.5 + 0.25) * size))
    } else if line > 0.0 {
        Some((line * size, 0.8 * line * size))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_rows_keep_their_baseline() {
        assert_eq!(spacing(None, 0.0, 12.0), None);
        assert_eq!(spacing(Some("Itim"), 1.25, 12.0), Some((15.0, 12.0)));
        assert_eq!(spacing(Some("Pacifico"), 1.25, 12.0), Some((15.0, 10.5)));
        assert!(spacing(Some("Pacifico"), 0.0, 12.0).unwrap().0 < 17.0);
    }

    #[test]
    fn font_choice_wraps_and_only_theme_follows_the_look() {
        let mut name = "Theme";
        for &(next, data) in FAMILIES {
            assert_eq!(name, next);
            select(name);
            if matches!(name, "Theme" | "System") {
                assert_eq!(current(Some("Outfit")), (name == "Theme").then_some("Outfit"));
            } else {
                assert_eq!(current(None), Some(name));
                assert_eq!(current(Some("Outfit")), Some(name));
                assert!(!files(name).is_empty());
                assert!(data.iter().all(|file| file.starts_with(&[0, 1, 0, 0])));
            }
            let previous = name;
            name = choice(name, 1);
            assert_eq!(choice(name, -1), previous);
        }
        assert_eq!(name, "Theme");
        select("missing");
        assert_eq!(current(Some("Outfit")), Some("Outfit"));
    }
}
