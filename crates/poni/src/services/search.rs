//! Search (fork): the apps in the Start menu and the Settings pages, found
//! from a small index built when search first opens, opened or uninstalled from the
//! island's Search page (Alt+Space).

use std::path::Path;
use std::sync::{RwLock, Mutex, OnceLock};
use crate::events::{AppEvent, EventSink};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Setting,
    File,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    /// A .lnk file or an `ms-settings:` address, for Explorer to open.
    pub target: String,
}

static INDEX: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
static HISTORY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static SINK: OnceLock<EventSink> = OnceLock::new();
#[derive(Default)]
struct FileSearch { requested: String, completed: String, results: Vec<Entry>, working: bool }
static FILES: Mutex<FileSearch> = Mutex::new(FileSearch { requested: String::new(), completed: String::new(), results: Vec::new(), working: false });

const SETTINGS: [(&str, &str); 22] = [
    ("Display", "ms-settings:display"),
    ("Sound", "ms-settings:sound"),
    ("Bluetooth & devices", "ms-settings:bluetooth"),
    ("Wi-Fi", "ms-settings:network-wifi"),
    ("Network & internet", "ms-settings:network"),
    ("Personalization", "ms-settings:personalization"),
    ("Apps & features", "ms-settings:appsfeatures"),
    ("Startup apps", "ms-settings:startupapps"),
    ("Default apps", "ms-settings:defaultapps"),
    ("Notifications", "ms-settings:notifications"),
    ("Power & battery", "ms-settings:batterysaver"),
    ("Storage", "ms-settings:storagesense"),
    ("Night light", "ms-settings:nightlight"),
    ("Taskbar", "ms-settings:taskbar"),
    ("Date & time", "ms-settings:dateandtime"),
    ("Language & region", "ms-settings:regionlanguage"),
    ("Privacy & security", "ms-settings:privacy"),
    ("Windows Update", "ms-settings:windowsupdate"),
    ("Optional features", "ms-settings:optionalfeatures"),
    ("About this PC", "ms-settings:about"),
    ("Mouse", "ms-settings:mousetouchpad"),
    ("Keyboard", "ms-settings:easeofaccess-keyboard"),
];

/// Read the Start menu once, off the UI thread.
pub fn start(sink: EventSink) {
    if SINK.set(sink).is_err() { return; }
    let _ = std::thread::Builder::new().name("poni-search-index".into()).spawn(|| {
        let mut found: Vec<Entry> = Vec::new();
        for var in ["ProgramData", "APPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                let dir = Path::new(&base).join("Microsoft").join("Windows").join("Start Menu").join("Programs");
                scan(&dir, 0, &mut found);
            }
        }
        found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        found.dedup_by(|a, b| a.name.to_lowercase() == b.name.to_lowercase());
        for (name, target) in SETTINGS {
            found.push(Entry { name: name.to_owned(), kind: Kind::Setting, target: target.to_owned() });
        }
        if let Ok(mut index) = INDEX.write() {
            *index = found;
        }
        if let Some(sink) = SINK.get() { sink.send(AppEvent::SearchReady); }
    });
}

fn scan(dir: &Path, depth: u32, out: &mut Vec<Entry>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for item in read.flatten() {
        let path = item.path();
        if path.is_dir() {
            if depth < 4 {
                scan(&path, depth + 1, out);
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            let Some(name) = path.file_stem().and_then(|n| n.to_str()) else { continue };
            let lower = name.to_lowercase();
            if lower.contains("uninstall") || lower.contains("readme") || lower.contains("license") || lower.contains("help") {
                continue;
            }
            out.push(Entry { name: name.to_owned(), kind: Kind::App, target: path.to_string_lossy().into_owned() });
        }
    }
}

/// The best matches, names that begin with the text first.
pub fn query(text: &str, limit: usize) -> Vec<Entry> {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        return HISTORY.lock().map(|items| items.iter().take(limit).cloned().collect()).unwrap_or_default();
    }
    let raw = text.trim().trim_matches('"');
    if Path::new(raw).is_absolute() {
        return vec![Entry { name: raw.to_owned(), kind: Kind::File, target: raw.to_owned() }];
    }
    let Ok(index) = INDEX.read() else { return Vec::new() };
    let mut hits: Vec<(u8, usize, &Entry)> = index
        .iter()
        .filter_map(|e| {
            let n = e.name.to_lowercase();
            let rank = if n.starts_with(&q) {
                0
            } else if n.split_whitespace().any(|w| w.starts_with(&q)) {
                1
            } else if n.contains(&q) {
                2
            } else {
                return None;
            };
            Some((rank + if e.kind == Kind::Setting { 3 } else { 0 }, n.len(), e))
        })
        .collect();
    hits.sort_by_key(|(rank, len, _)| (*rank, *len));
    let mut entries: Vec<_> = hits.into_iter().take(limit).map(|(_, _, e)| e.clone()).collect();
    if let Ok(files) = FILES.lock() {
        if files.completed == q {
            for file in &files.results {
                if entries.len() == limit { break; }
                entries.push(file.clone());
            }
        }
    }
    entries
}

/// Ask the Windows Search index for files, off the UI thread. At most one
/// query worker exists; while it runs, later keystrokes replace its pending
/// query. No recursive file scan or polling while the page is closed.
pub fn files(text: &str) {
    let text = text.trim().to_ascii_lowercase();
    if text.len() < 2 || Path::new(&text).is_absolute() { return; }
    let Ok(mut state) = FILES.lock() else { return };
    if state.requested == text { return; }
    state.requested = text;
    if state.working { return; }
    state.working = true;
    drop(state);
    if std::thread::Builder::new().name("poni-search-files".into()).spawn(|| {
        let _com = crate::services::http::MtaGuard::new();
        loop {
            let request = match FILES.lock() { Ok(s) => s.requested.clone(), Err(_) => return };
            let results = indexed_files(&request);
            let Ok(mut state) = FILES.lock() else { return };
            if state.requested != request { continue; }
            state.completed = request;
            state.results = results;
            state.working = false;
            drop(state);
            if let Some(sink) = SINK.get() { sink.send(AppEvent::SearchReady); }
            break;
        }
    }).is_err() {
        if let Ok(mut state) = FILES.lock() { state.working = false; }
    }
}

fn indexed_files(query: &str) -> Vec<Entry> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHCreateItemFromParsingName, IShellItem, IEnumShellItems, BHID_EnumItems, SIGDN_FILESYSPATH};
    let encoded: String = query.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("search-ms:query={encoded}")), None) else { return Vec::new() };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return Vec::new() };
        let mut out = Vec::new();
        for _ in 0..8 {
            let mut values = [None];
            let mut fetched = 0;
            if items.Next(&mut values, Some(&mut fetched)).is_err() || fetched == 0 { break; }
            let Some(item) = values[0].take() else { break };
            let Ok(ptr) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let path = ptr.to_string().ok();
            CoTaskMemFree(Some(ptr.0.cast()));
            if let Some(target) = path {
                let name = Path::new(&target).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| target.clone());
                out.push(Entry { name, kind: Kind::File, target });
            }
        }
        out
    }
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

#[cfg(not(windows))]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

/// Open an app or a Settings page the way Explorer would.
pub fn open(entry: &Entry) {
    if let Ok(mut history) = HISTORY.lock() {
        history.retain(|item| item.target != entry.target);
        history.insert(0, entry.clone());
        history.truncate(10);
    }
    if entry.kind == Kind::Setting { let _ = std::process::Command::new("explorer.exe").arg(&entry.target).spawn(); }
    else { crate::shell::open(&entry.target); }
}

/// Run the app's own uninstaller (found by its name in the uninstall list
/// of the registry), or open Settings → Apps when it has none (a Store app).
pub fn uninstall(name: &str) {
    let n = name.replace('\'', "''");
    let script = format!(
        "$n='{n}'; \
         $keys='HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'; \
         $app=Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -and $_.UninstallString -and ($_.DisplayName -like \"*$n*\") }} | Select-Object -First 1; \
         if ($app) {{ Start-Process cmd.exe -ArgumentList ('/c \"' + $app.UninstallString + '\"') }} else {{ Start-Process 'ms-settings:appsfeatures' }}"
    );
    let _ = hidden(std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])).spawn();
}
