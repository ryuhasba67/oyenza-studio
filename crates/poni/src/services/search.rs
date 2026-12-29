//! Share an app index between Start and the island. Only the island also looks up settings and files.

use std::path::Path;
use std::sync::{RwLock, Mutex, OnceLock};
use crate::events::{AppEvent, EventSink};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Setting,
    File,
    ThisPc,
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

const SETTINGS: &[(&str, &str)] = &[
    ("Settings", "ms-settings:"),
    ("Accounts · Your info", "ms-settings:yourinfo"),
    ("Sign-in options", "ms-settings:signinoptions"),
    ("Email & accounts", "ms-settings:emailandaccounts"),
    ("Clipboard history", "ms-settings:clipboard"),
    ("Windows Security", "ms-settings:windowsdefender"),
    ("Windows Search", "ms-settings:search"),
    ("Printers & scanners", "ms-settings:printers"),
    ("Camera privacy", "ms-settings:privacy-webcam"),
    ("Microphone privacy", "ms-settings:privacy-microphone"),
    ("Location", "ms-settings:privacy-location"),
    ("Background wallpaper", "ms-settings:personalization-background"),
    ("Themes", "ms-settings:themes"),
    ("Colors", "ms-settings:colors"),
    ("Lock screen", "ms-settings:lockscreen"),
    ("Start menu", "ms-settings:personalization-start"),
    ("Multitasking", "ms-settings:multitasking"),
    ("Remote Desktop", "ms-settings:remotedesktop"),
    ("Recovery", "ms-settings:recovery"),
    ("Activation", "ms-settings:activation"),
    ("Windows Update history", "ms-settings:windowsupdate-history"),
    ("VPN", "ms-settings:network-vpn"),
    ("Proxy", "ms-settings:network-proxy"),
    ("Ethernet", "ms-settings:network-ethernet"),
    ("Mobile hotspot", "ms-settings:network-mobilehotspot"),
    ("Game Mode", "ms-settings:gaming-gamemode"),
    ("Fonts", "ms-settings:fonts"),
    ("Touchpad", "ms-settings:devices-touchpad"),
    ("Accessibility", "ms-settings:easeofaccess"),
    ("Magnifier", "ms-settings:easeofaccess-magnifier"),
    ("Narrator", "ms-settings:easeofaccess-narrator"),
    ("Graphics", "ms-settings:display-advancedgraphics"),
    ("Advanced display", "ms-settings:display-advanced"),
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

/// Enumerate shell apps once. Re-read shortcut changes on opening Search,
/// even when Start hasn't been opened since an app was added.
pub fn start(sink: EventSink) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    let _ = SINK.set(sink);
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    if std::thread::Builder::new().name("poni-search-index".into()).spawn(|| {
        let _com = crate::services::http::MtaGuard::new();
        INSTALLED.get_or_init(crate::dock_pins::installed_apps);
        refresh_shortcuts(&shortcuts());
        BUSY.store(false, Ordering::Release);
    }).is_err() { BUSY.store(false, Ordering::Release); }
}

static INSTALLED: OnceLock<Vec<Entry>> = OnceLock::new();

pub(crate) fn refresh_shortcuts(links: &[Entry]) {
    let Some(installed) = INSTALLED.get() else { return };
    let mut found = links.to_vec();
    found.extend_from_slice(installed);
    found.sort_by_cached_key(|e| e.name.to_lowercase());
    found.dedup_by(|a, b| a.name.to_lowercase() == b.name.to_lowercase());
    for &(name, target) in SETTINGS {
        found.push(Entry { name: name.to_owned(), kind: Kind::Setting, target: target.to_owned() });
    }
    if let Ok(mut index) = INDEX.write() {
        if index.iter().map(|e| (&e.name, &e.target)).eq(found.iter().map(|e| (&e.name, &e.target))) { return; }
        *index = found;
    }
    if let Some(sink) = SINK.get() { sink.send(AppEvent::AppsReady); }
}

pub(crate) fn shortcuts() -> Vec<Entry> {
    let mut found = Vec::new();
    for var in ["ProgramData", "APPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            scan(&Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut found);
        }
    }
    found
}

fn auxiliary_shortcut(name: &str) -> bool {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "uninstall" | "readme" | "license" | "help"))
}

#[test]
fn app_names_can_contain_uninstall_and_help() {
    for app in ["AVLUninstallerMaster", "Revo Uninstaller", "HelpDesk"] {
        assert!(!auxiliary_shortcut(app));
    }
    for action in ["Uninstall App", "App - Uninstall", "Readme", "App_Help", "LICENSE.txt"] {
        assert!(auxiliary_shortcut(action));
    }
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
            if auxiliary_shortcut(name) {
                continue;
            }
            out.push(Entry { name: name.to_owned(), kind: Kind::App, target: path.to_string_lossy().into_owned() });
        }
    }
}

/// Use only an already indexed shortcut when Windows supplies no notification logo.
pub fn shortcut(name: &str) -> Option<String> {
    INDEX.read().ok()?.iter()
        .find(|e| e.kind == Kind::App && e.name.eq_ignore_ascii_case(name))
        .map(|e| e.target.clone())
}

#[cfg(test)]
pub(crate) fn seed_test_apps() {
    let mut index = INDEX.write().unwrap();
    *index = ["Calculator", "Calendar", "Camera", "Mail", "Notes", "Paint", "Photos"].map(|name| Entry {
        name: name.into(), target: format!("{name}.lnk"), kind: Kind::App,
    }).to_vec();
    index.push(Entry { name: "Clipboard history".into(), target: "ms-settings:clipboard".into(), kind: Kind::Setting });
    drop(index);
    assert_eq!(apps("C").len(), 3);
    assert_eq!(query("C", 10).len(), 5);
}

fn app_term(q: &str) -> &str {
    q.strip_suffix(".exe").or_else(|| q.strip_suffix(".lnk")).filter(|s| !s.is_empty()).unwrap_or(q)
}

#[cfg(test)]
pub(crate) fn index_for_test() {
    INSTALLED.get_or_init(crate::dock_pins::installed_apps);
    refresh_shortcuts(&shortcuts());
}

pub fn apps(text: &str) -> Vec<Entry> {
    let raw = text.trim().trim_matches('"');
    let path = Path::new(raw);
    if path.is_absolute() {
        if crate::dock_pins::desktop_target(raw).is_none() || !path.is_file() { return Vec::new(); }
        return vec![Entry { name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            kind: Kind::App, target: raw.to_owned() }];
    }
    let q = raw.to_lowercase();
    INDEX.read().map(|items| items.iter()
        .filter(|e| e.kind == Kind::App && e.name.to_lowercase().contains(app_term(&q)))
        .cloned().collect()).unwrap_or_default()
}

/// The best matches, names that begin with the text first.
pub fn query(text: &str, limit: usize) -> Vec<Entry> {
    if limit == 0 { return Vec::new(); }
    let raw = text.trim().trim_matches('"');
    let q = raw.to_lowercase();
    if q.is_empty() {
        return HISTORY.lock().map(|items| items.iter().take(limit).cloned().collect()).unwrap_or_default();
    }
    if Path::new(raw).is_absolute() {
        let name = Path::new(raw).file_name().and_then(|n| n.to_str()).unwrap_or(raw);
        return vec![Entry { name: name.to_owned(), kind: Kind::File, target: raw.to_owned() }];
    }
    let Ok(index) = INDEX.read() else { return Vec::new() };
    let mut hits: Vec<(u8, usize, &Entry)> = index
        .iter()
        .filter_map(|e| {
            let n = e.name.to_lowercase();
            let term = if e.kind == Kind::App { app_term(&q) } else { &q };
            let rank = if n == term {
                0
            } else if n.starts_with(term) {
                1
            } else if n.split_whitespace().any(|w| w.starts_with(term)) {
                2
            } else if n.contains(term) {
                3
            } else {
                return None;
            };
            Some((rank, n.len(), e))
        })
        .collect();
    hits.sort_by_key(|(rank, len, _)| (*rank, *len));
    let limit = limit.saturating_sub(1);
    let mut entries: Vec<_> = hits.into_iter().take(limit).map(|(_, _, e)| e.clone()).collect();
    if let Ok(files) = FILES.lock() {
        if files.completed == q {
            // Leave room for files even when many app names match the same prefix.
            entries.truncate(limit.saturating_sub(files.results.len().min(limit / 3)));
            for file in &files.results {
                if entries.len() == limit { break; }
                entries.push(file.clone());
            }
        }
    }
    entries.push(Entry { name: "Search this PC in File Explorer".into(), target: raw.into(), kind: Kind::ThisPc });
    entries
}

/// Ask the Windows Search index for files, off the UI thread. At most one
/// query worker exists; while it runs, later keystrokes replace its pending
/// query. No recursive file scan or polling while the page is closed.
pub fn files(text: &str) {
    let text = text.trim().trim_matches('"').to_lowercase();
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

fn search_uri(query: &str) -> String {
    let encoded: String = query.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("search-ms:query={encoded}")
}

#[test]
fn explorer_scope_cannot_be_overridden_by_query() {
    assert_eq!(search_uri("a &b"), "search-ms:query=a%20%26b");
}

fn indexed_files(query: &str) -> Vec<Entry> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHCreateItemFromParsingName, IShellItem, IEnumShellItems, BHID_EnumItems, SIGDN_FILESYSPATH};
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(search_uri(query)), None) else { return Vec::new() };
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
    if entry.kind == Kind::ThisPc {
        // An explicit search may traverse locations outside the Windows index.
        let uri = format!("{}&crumb=location:shell%3AMyComputerFolder,include,recursive", search_uri(&entry.target));
        let _ = std::process::Command::new("explorer.exe").arg(uri).spawn();
        return;
    }
    if let Ok(mut history) = HISTORY.lock() {
        history.retain(|item| item.target != entry.target);
        history.insert(0, entry.clone());
        history.truncate(10);
    }
    if entry.kind == Kind::Setting { let _ = std::process::Command::new("explorer.exe").arg(&entry.target).spawn(); }
    else if let Some(id) = crate::dock_pins::app_id(&entry.target) { crate::shell::open_app(id); }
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
