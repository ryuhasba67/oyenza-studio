//! Outfit is built in. Other private fonts are pinned to the files that shipped in R30.
use poni_core::addons::AddonFile;
use std::cell::Cell;
use std::path::Path;

pub const OUTFIT: &[&[u8]] = &[
    include_bytes!("../res/fonts/Outfit-Regular.ttf"),
    include_bytes!("../res/fonts/Outfit-Medium.ttf"),
    include_bytes!("../res/fonts/Outfit-SemiBold.ttf"),
    include_bytes!("../res/fonts/Outfit-Bold.ttf"),
];

const FAMILIES: &[(&str, &[AddonFile])] = &[
    ("Theme", &[]),
    ("System", &[]),
    ("Outfit", &[]),
    ("Itim", &[
        AddonFile { name: "Itim-Regular.ttf", size: 371384, sha256: "9164d7eb92ca717b53b07193e3445c96782222d24215151b8d2851b576b17645", url: None },
    ]),
    ("Mali", &[
        AddonFile { name: "Mali-Regular.ttf", size: 112756, sha256: "e3212f0f9be130743d32a4f174b7d79628daa5db0d72ca4c63c799ae465597bb", url: None },
        AddonFile { name: "Mali-Bold.ttf", size: 112176, sha256: "3e2f421036c3f91eb5ef34650a5cd2116c737a542147769437a9856a455d4462", url: None },
    ]),
    ("Pangolin", &[
        AddonFile { name: "Pangolin-Regular.ttf", size: 593408, sha256: "cf4f0a46704c7859d4943320fce6c6d06cc7dc450ef971c3676ef36f9f482299", url: None },
    ]),
    ("Bellota", &[
        AddonFile { name: "Bellota-Regular.ttf", size: 194464, sha256: "d46806f9c5fd46cd6bf1c261bfa46b2d22503130d585451dc7863d8ce80524fc", url: None },
        AddonFile { name: "Bellota-Bold.ttf", size: 201076, sha256: "2120a9b5c3c92e7fe7cf4e964e925ac04cb013c63ac72da4a756ae6ed872e97b", url: None },
    ]),
    ("Patrick Hand", &[
        AddonFile { name: "PatrickHand-Regular.ttf", size: 214772, sha256: "0f173b3e6cb6d1af25babf7f0057c5ac4ee11f9992b0469bb817e967ef4ad0fc", url: None },
    ]),
    ("Dancing Script", &[
        AddonFile { name: "DancingScript[wght].ttf", size: 133636, sha256: "21808625578fe8d8cd10cb684be546dca077b27cd03a53a2f1ec11dc743c924c", url: None },
    ]),
    ("Pacifico", &[
        AddonFile { name: "Pacifico-Regular.ttf", size: 329380, sha256: "5b6c0d5334a7bf77dea52b975c5a0c408878c0f7115ed5b6fb151f634b7bf701", url: None },
    ]),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    BuiltIn,
    Loading,
    Ready,
    Failed,
    RemoveFailed,
}

// The island, Settings, dock and flyouts share one UI thread but own separate renderers.
thread_local! {
    static SELECTED: Cell<&'static str> = const { Cell::new("Outfit") };
}

pub fn choice(name: &str, step: i32) -> &'static str {
    let i = FAMILIES.iter().position(|f| f.0 == name).unwrap_or(2);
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

pub fn pack(name: &str) -> &'static [AddonFile] {
    FAMILIES.iter().find(|f| f.0 == name).map_or(&[], |f| f.1)
}

fn url(file: &AddonFile) -> String {
    let name = file.name.replace('[', "%5B").replace(']', "%5D");
    format!("https://raw.githubusercontent.com/ryuhasba67/oyenza-studio/c3c0127d01942c958fabb1401e3253d57c121f63/crates/poni/res/fonts/{name}")
}

fn load(folder: &Path, name: &str, mut fetch: impl FnMut(&AddonFile) -> Option<Vec<u8>>) -> Option<Vec<Vec<u8>>> {
    let mut data = Vec::new();
    for file in pack(name) {
        let path = folder.join(file.name);
        if std::fs::metadata(&path).is_ok_and(|m| m.len() == file.size) {
            if let Ok(bytes) = std::fs::read(&path) {
                if file.matches(&bytes) {
                    data.push(bytes);
                    continue;
                }
            }
        }
        let bytes = fetch(file)?;
        if !file.matches(&bytes) { return None; }
        poni_core::store::write_bytes_atomic(&path, &bytes).ok()?;
        data.push(bytes);
    }
    (!data.is_empty()).then_some(data)
}

pub fn remove(folder: &Path, name: &str) -> std::io::Result<()> {
    for file in pack(name) {
        if let Err(e) = std::fs::remove_file(folder.join(file.name)) {
            if e.kind() != std::io::ErrorKind::NotFound { return Err(e); }
        }
    }
    Ok(())
}

#[cfg(windows)]
pub fn request(name: &'static str, sink: crate::events::EventSink) -> std::io::Result<()> {
    use crate::services::http;
    std::thread::Builder::new().name("poni-font".into()).spawn(move || {
        let _com = http::MtaGuard::new();
        let mut client = None;
        let data = load(&crate::paths::addons_dir().join("fonts"), name, |file| {
            let http = client.get_or_insert_with(|| http::Client::new("Oyenza Studio").ok()).as_ref()?;
            let (code, bytes) = http.get_bytes(&url(file), std::time::Duration::from_secs(12), file.size, |_| {}).ok()?;
            (code == 200).then_some(bytes)
        });
        sink.send(crate::events::AppEvent::FontLoaded(name, data));
    })?;
    Ok(())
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
                if name == "Outfit" {
                    assert!(OUTFIT.iter().all(|file| file.starts_with(&[0, 1, 0, 0])));
                } else {
                    assert!(!data.is_empty());
                    for file in data {
                        assert!(file.matches(&source(file)), "{}", file.name);
                        assert!(!url(file).contains('['));
                    }
                }
            }
            let previous = name;
            name = choice(name, 1);
            assert_eq!(choice(name, -1), previous);
        }
        assert_eq!(name, "Theme");
        select("missing");
        assert_eq!(current(Some("Outfit")), Some("Outfit"));
    }

    fn source(file: &AddonFile) -> Vec<u8> {
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("res/fonts").join(file.name)).unwrap()
    }

    #[test]
    fn optional_fonts_verify_cache_and_remove_only_the_selected_family() {
        let folder = std::env::temp_dir().join(format!("poni-font-test-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let get = |f: &AddonFile| Some(source(f));
        assert!(load(&folder, "Mali", |f| f.name.ends_with("Regular.ttf").then(|| source(f))).is_none());
        let mali = load(&folder, "Mali", |f| {
            assert_eq!(f.name, "Mali-Bold.ttf");
            get(f)
        }).unwrap();
        assert_eq!(mali.len(), 2);
        assert_eq!(load(&folder, "Mali", |_| panic!("offline")).unwrap(), mali);
        assert!(load(&folder, "Itim", get).is_some());
        std::fs::write(folder.join(pack("Mali")[0].name), vec![0; mali[0].len()]).unwrap();
        assert!(load(&folder, "Mali", |_| Some(vec![0; 5])).is_none());
        assert!(load(&folder, "Mali", |f| Some(vec![0; f.size as usize])).is_none());
        assert_eq!(load(&folder, "Mali", get).unwrap(), mali);
        remove(&folder, "Mali").unwrap();
        assert!(load(&folder, "Mali", |_| None).is_none());
        assert!(load(&folder, "Itim", |_| None).is_some());
        remove(&folder, "Itim").unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
