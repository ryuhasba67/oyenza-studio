//! Portable preferences only. New settings stay private until explicitly listed.
use crate::settings::{Settings, SETTINGS_VERSION};
use crate::store::{parse_json, save_json_atomic};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const FIELDS: &[&str] = &[
    "settings_version", "theme", "app_font", "idle_style", "glow", "glow_color",
    "glow_width", "glow_speed", "aura_color", "aura_rgb", "use_24h", "hover_delay_ms",
    "collapse_delay_ms", "expanded_width", "hide_in_fullscreen", "monitor", "island_x",
    "start_page", "remember_page", "hidden_tabs", "tab_order", "auto_power_saving",
    "system_history", "game_detect", "game_stats", "game_fps", "game_gpu", "game_temp",
    "game_cpu", "game_cpu_temp", "game_ram", "dock",
];
const DOCK: &[&str] = &[
    "edge", "monitors", "hide", "monitor_apps", "apps", "floating", "full_width", "zoom",
    "speed", "vertical_align", "hide_fullscreen", "replace_windows", "tray", "height",
    "status_order", "badges", "desktop", "desktop_line", "mic", "network", "net_speed",
    "quick", "battery", "language", "start_cat", "start_logo", "wheel_volume", "icon_scale",
    "opacity", "glass_blur", "follow_theme", "reserve_space", "previews", "number_keys",
    "win_v", "alt_tab", "start", "search", "sound", "clock", "size", "gap", "pins",
    "added_start_pins", "start_slots", "hidden_start_pins", "sync_windows_pins",
];

fn project(s: &Settings) -> Value {
    let mut value = json!(s);
    value.as_object_mut().unwrap().retain(|k, _| FIELDS.contains(&k.as_str()) || k == "dock_options");
    value["dock_options"].as_object_mut().unwrap().retain(|k, _| DOCK.contains(&k.as_str()));
    value
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid or incompatible settings backup")
}

fn merge(current: &Settings, data: &Value) -> io::Result<Settings> {
    if data["settings_version"] != SETTINGS_VERSION || !data["dock_options"].is_object() {
        return Err(invalid());
    }
    let mut value = json!(current);
    for &key in FIELDS {
        value[key] = data.get(key).ok_or_else(invalid)?.clone();
    }
    let dock = value["dock_options"].as_object_mut().unwrap();
    for &key in DOCK {
        // Empty Start lists are omitted in settings.json.
        dock.remove(key);
        if let Some(v) = data["dock_options"].get(key) {
            dock.insert(key.into(), v.clone());
        }
    }
    // Reuse the settings.json reader instead of linking a second Settings deserializer.
    let next: Settings = parse_json(&value.to_string()).map_err(|_| invalid())?;
    // JSON round trips can change the low bits of an f64 without changing the stored f32.
    let mut expected = project(&next.clone().sanitized());
    for (key, bounds) in [("island_x", 0.0..=1.0), ("expanded_width", 480.0..=900.0)] {
        if let Some(number) = data[key].as_f64() {
            if !bounds.contains(&number) { return Err(invalid()); }
            expected[key] = data[key].clone();
        }
    }
    let d = &next.dock_options;
    let label = |text: &str| !text.is_empty() && text.len() <= 256 && !text.chars().any(char::is_control);
    let tabs = |v: &[String]| v.len() <= 128 && v.iter().all(|t| label(t));
    if (d.height != 0 && !(32..=104).contains(&d.height))
        || !label(&next.app_font) || !label(&next.start_page)
        || !tabs(&next.hidden_tabs) || !tabs(&next.tab_order) || !tabs(&d.status_order)
        || d.start_slots.iter().any(|s| s.paths.is_empty() || s.folder.as_deref().is_some_and(|f| !label(f)))
        || expected != *data
    {
        return Err(invalid());
    }
    Ok(next)
}

fn encoded(s: &Settings) -> io::Result<Vec<u8>> {
    let data = project(s);
    merge(s, &data)?;
    let bytes = serde_json::to_vec_pretty(&data)?;
    if bytes.len() as u64 > MAX_BYTES { return Err(invalid()); }
    Ok(bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if result.is_err() { let _ = std::fs::remove_file(path); }
    result
}

fn filename() -> String {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("Oyenza-settings-{stamp}.json")
}

/// The Save dialog confirms replacement. Stage beside the chosen file without
/// ever truncating an unrelated .tmp file in the user's directory.
pub fn export_to(path: &Path, s: &Settings) -> io::Result<()> {
    if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json")) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Choose a .json file"));
    }
    let temp = path.with_file_name(filename()).with_extension("tmp");
    write_new(&temp, &encoded(s)?)?;
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(temp);
        return Err(e);
    }
    Ok(())
}

/// Save a separate recovery file. Never replace an earlier export.
fn recovery_copy(dir: &Path, s: &Settings) -> io::Result<PathBuf> {
    let bytes = encoded(s)?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(filename());
    write_new(&path, &bytes)?;
    Ok(path)
}

/// Validate before writing anything. The existing configuration remains live on failure.
pub fn restore(path: &Path, file: &Path, current: &Settings, allowed: impl Fn(&Settings) -> bool) -> io::Result<(Settings, PathBuf)> {
    let mut input = String::new();
    File::open(file)?.take(MAX_BYTES + 1).read_to_string(&mut input)?;
    if input.len() as u64 > MAX_BYTES { return Err(invalid()); }
    let next = merge(current, &parse_json(&input).map_err(|_| invalid())?)?;
    if !allowed(&next) { return Err(invalid()); }
    let backup = recovery_copy(&path.with_file_name("Backups"), current)?;
    save_json_atomic(path, &next)?;
    Ok((next, backup))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{StartIcon, StartSlot, Theme};

    #[test]
    fn backup_round_trip_restores_layout_without_copying_private_data() {
        let mut s = Settings { theme: Theme::Glass, app_font: "Mali".into(), auto_power_saving: true,
            tab_order: vec!["notes".into(), "media".into()], ..Settings::default() };
        let d = &mut s.dock_options;
        d.win_v = false;
        d.pins = Some(vec![r"C:\Apps\Tool.exe".into()]);
        d.added_start_pins = d.pins.clone().unwrap();
        d.start_slots.push(StartSlot { folder: Some("Công cụ".into()), icon: StartIcon::Bolt, paths: d.added_start_pins.clone() });
        d.removed_recommendations.push("private".into());
        d.windows_pins = Some(vec!["private".into()]);
        s.addons.insert("private".into(), true);
        let data = project(&s);
        assert!(!data.to_string().contains("private"));
        for name in ["notifications", "record", "clipboard", "usage", "addons"] {
            assert!(data.get(name).is_none(), "{name}");
        }
        assert!(data["dock_options"].get("windows_pins").is_none());
        assert_eq!(data["dock_options"]["sync_windows_pins"], true);
        let restored = merge(&Settings::default(), &data).unwrap();
        assert_eq!(project(&restored), data);
        assert!(restored.addons.is_empty());
        let reset = merge(&s, &project(&Settings::default())).unwrap();
        assert!(reset.dock_options.start_slots.is_empty() && reset.addons["private"]);
        assert_eq!(reset.dock_options.removed_recommendations, ["private"]);
    }

    #[test]
    fn saved_island_positions_survive_json_rounding() {
        let mut s = Settings::default();
        for n in 1..100 {
            s.island_x = Some(n as f32 / 101.0);
            let input: Value = parse_json(&project(&s).to_string()).unwrap();
            assert_eq!(merge(&Settings::default(), &input).unwrap().island_x, s.island_x);
        }
    }

    #[test]
    fn reject_bad_data_and_require_a_recovery_copy_before_commit() {
        let dir = std::env::temp_dir().join(format!("oyenza-backup-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.json");
        let old = Settings::default();
        save_json_atomic(&path, &old).unwrap();
        let original = std::fs::read(&path).unwrap();
        let mut next = old.clone();
        next.aura_rgb = [1, 2, 3];
        let file = dir.join("Bản sao Oyenza.JSON");
        std::fs::write(&file, "old export").unwrap();
        assert!(export_to(&dir.join("wrong.txt"), &next).is_err());
        let mut invalid = next.clone();
        invalid.expanded_width = 1.0;
        assert!(export_to(&file, &invalid).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old export");
        export_to(&file, &next).unwrap();
        for (key, bad) in [("theme", json!("unknown")), ("settings_version", json!(0)), ("expanded_width", json!(1)), ("island_x", json!(1.00000001)), ("addons", json!({}))] {
            let mut data = project(&next);
            data[key] = bad;
            assert!(merge(&old, &data).is_err());
        }
        let bad = dir.join("bad.json");
        for input in ["{".into(), format!("{}{}", project(&next), " ".repeat(MAX_BYTES as usize))] {
            std::fs::write(&bad, input).unwrap();
            assert!(restore(&path, &bad, &old, |_| true).is_err());
        }
        assert!(restore(&path, &file, &old, |_| false).is_err());
        assert!(!dir.join("Backups").exists());
        std::fs::write(dir.join("Backups"), "blocked").unwrap();
        assert!(restore(&path, &file, &old, |_| true).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_file(dir.join("Backups")).unwrap();
        let (loaded, backup) = restore(&path, &file, &old, |_| true).unwrap();
        assert_eq!(loaded, next);
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(backup).unwrap()).unwrap(), project(&old));
        assert_eq!(serde_json::from_slice::<Settings>(&std::fs::read(&path).unwrap()).unwrap(), next);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
