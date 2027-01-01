//! Read the same shell export as Export-StartLayout. Never alter Windows pins.
use super::*;
use poni_core::settings::StartSlot;
use std::sync::{Arc, Mutex};
use windows::core::{IUnknown_Vtbl, GUID, HRESULT};
use windows::Win32::System::Com::{CoCreateGuid, CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

windows_core::imp::define_interface!(IStartLayoutCmdlet, LayoutVtbl, 0x0bac4102_61e9_48a5_93dd_d295aba65369);
#[repr(C)]
pub struct LayoutVtbl {
    base: IUnknown_Vtbl,
    export: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR) -> HRESULT,
}

fn export() -> Option<serde_json::Value> {
    // First IUnknown method after Release on IStartLayoutCmdlet (LPWStr).
    let class = GUID::from_u128(0x75ab852c_0441_46d4_a205_ef0a33f98255);
    let layout: IStartLayoutCmdlet = unsafe { CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let file = std::env::temp_dir().join(format!("oyenza-{:?}.json", unsafe { CoCreateGuid() }.ok()?));
    let path = HSTRING::from(file.as_os_str());
    let result = unsafe { (layout.vtable().export)(layout.as_raw(), PCWSTR(path.as_ptr())) };
    let bytes = result.ok().ok().and_then(|_| std::fs::read(&file).ok());
    let _ = std::fs::remove_file(file);
    let bytes = bytes?;
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()
}

#[derive(Clone)]
pub(super) struct Tile {
    pub label: String,
    pub path: String,
    pub icon: Option<Image>,
    pub children: Vec<Tile>,
    pub folder_icon: poni_core::settings::StartIcon,
}
impl Tile {
    pub(super) fn same_pins(a: &[Tile], b: &[Tile]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| {
            a.path == b.path && a.label == b.label && a.folder_icon == b.folder_icon
                && Self::same_icon(&a.icon, &b.icon) && Self::same_pins(&a.children, &b.children)
        })
    }

    fn same_icon(a: &Option<Image>, b: &Option<Image>) -> bool {
        match (a, b) {
            // Newly decoded copies get distinct image IDs even for identical pixels.
            (Some(a), Some(b)) => Arc::ptr_eq(a, b)
                || (a.width == b.width && a.height == b.height && a.pixels == b.pixels),
            (None, None) => true,
            _ => false,
        }
    }

    fn find<'a>(tiles: &'a [Tile], path: &str, id: &str) -> Option<&'a str> {
        tiles.iter().find_map(|t| {
            if !t.children.is_empty() {
                Self::find(&t.children, path, id)
            } else if t.path.eq_ignore_ascii_case(path)
                || crate::dock_pins::app_id(&t.path).is_some_and(|app| app.eq_ignore_ascii_case(id))
            {
                Some(t.path.as_str())
            } else {
                None
            }
        })
    }

    // Filter the displayed copy after grouping. Filtering the flattened
    // export would shift the boundaries of every folder after this pin.
    pub(super) fn visible(&mut self, hidden: &[String]) -> bool {
        if self.children.is_empty() {
            return !hidden.iter().any(|p| p.eq_ignore_ascii_case(&self.path));
        }
        self.children.retain_mut(|child| child.visible(hidden));
        !self.children.is_empty()
    }

    fn app(path: String) -> Self {
        let name = app_label(&path);
        Self {
            folder_icon: Default::default(),
            label: clean_label(&name).to_owned(),
            icon: icon_of(&path),
            path,
            children: Vec::new(),
        }
    }
    pub fn open(&self) {
        if let Some(id) = crate::dock_pins::app_id(&self.path) {
            crate::shell::open_app(id);
        } else {
            crate::shell::open(&self.path);
        }
    }
}

fn shortcut_path(raw: &str) -> Option<String> {
    let mut path = raw.to_owned();
    for key in [
        "ALLUSERSPROFILE",
        "APPDATA",
        "ProgramData",
        "USERPROFILE",
        "LOCALAPPDATA",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "SystemRoot",
    ] {
        let token = format!("%{key}%");
        if raw.get(..token.len()).is_some_and(|s| s.eq_ignore_ascii_case(&token)) {
            path = format!("{}{}", std::env::var(key).ok()?, &raw[token.len()..]);
            break;
        }
    }
    let p = std::path::Path::new(&path);
    (p.is_absolute() && p.extension()?.eq_ignore_ascii_case("lnk")).then_some(path)
}

// Windows exports the contents of each folder inline. The pinned grid's
// accessibility peers provide the missing boundaries even while Start is closed.
fn grid() -> Option<Vec<(String, usize)>> {
    use windows::core::VARIANT;
    use windows::Win32::UI::Accessibility::*;
    unsafe {
        let mut hwnd = HWND::default();
        while let Ok(h) = FindWindowExW(None, hwnd, w!("Windows.UI.Core.CoreWindow"), None) {
            hwnd = h;
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if !crate::services::sysmon::exe_path(pid).is_some_and(|p| name_of(&p).eq_ignore_ascii_case("StartMenuExperienceHost")) {
                continue;
            }
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = ui.ElementFromHandle(h).ok()?;
            let by_id = ui
                .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("PinnedList"))
                .ok()?;
            let list = root.FindFirst(TreeScope_Descendants, &by_id).ok()?;
            let cells = list.FindAll(TreeScope_Children, &ui.CreateTrueCondition().ok()?).ok()?;
            let mut result = Vec::new();
            for i in 0..cells.Length().ok()?.min(256) {
                let cell = cells.GetElement(i).ok()?;
                let name = cell.CurrentName().ok()?.to_string();
                if !cell.CurrentAutomationId().ok()?.is_empty() {
                    result.push((name, 0));
                } else {
                    let (label, description) = name.rsplit_once(',')?;
                    let count = description
                        .split(|c: char| !c.is_ascii_digit())
                        .find(|n| !n.is_empty())?
                        .parse::<usize>()
                        .ok()?;
                    if count == 0 || count > 256 {
                        return None;
                    }
                    result.push((label.trim().to_owned(), count));
                }
            }
            return Some(result);
        }
    }
    None
}

fn group(pins: Vec<Tile>, grid: Vec<(String, usize)>) -> Vec<Tile> {
    // A stale/virtualized grid must never swallow or shift a shortcut.
    if grid.iter().map(|(_, n)| (*n).max(1)).sum::<usize>() != pins.len() {
        return pins;
    }
    let mut source = pins.into_iter();
    grid.into_iter()
        .map(|(label, count)| {
            if count == 0 {
                let mut tile = source.next().unwrap();
                if !label.is_empty() {
                    tile.label = label;
                }
                tile
            } else {
                Tile {
                    folder_icon: Default::default(),
                    label,
                    children: source.by_ref().take(count).collect(),
                    path: String::new(),
                    icon: None,
                }
            }
        })
        .collect()
}

fn pinned_list(value: &serde_json::Value) -> Vec<Tile> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .take(256)
        .filter_map(|v| {
            if let Some(folder) = v.get("folder") {
                let children = pinned_list(&folder["pinnedList"]);
                return (!children.is_empty()).then(|| Tile {
                    folder_icon: Default::default(),
                    label: folder["name"].as_str().unwrap_or("Folder").into(),
                    children,
                    icon: None,
                    path: String::new(),
                });
            }
            let path = if let Some(s) = v["desktopAppLink"].as_str() {
                shortcut_path(s)?
            } else if let Some(id) = v["desktopAppId"].as_str() {
                crate::dock_pins::desktop_target(id)?
            } else {
                let id = v["packagedAppId"].as_str()?;
                if !crate::shell::app_id_ok(id) {
                    return None;
                }
                format!("shell:AppsFolder\\{id}")
            };
            Some(Tile::app(path))
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Profile {
    pub name: String,
    pub email: String,
    pub photo: Option<Image>,
}

fn account_email(name: &str) -> Option<String> {
    use windows::Win32::NetworkManagement::NetManagement::{NetApiBufferFree, NetUserGetInfo, USER_INFO_24};
    let mut buf = std::ptr::null_mut();
    // Level 24 returns the online identity associated with this local Windows login.
    unsafe {
        if NetUserGetInfo(None, &HSTRING::from(name), 24, &mut buf) != 0 || buf.is_null() { return None; }
        let info = &*buf.cast::<USER_INFO_24>();
        let principal = info.usri24_internet_principal_name;
        let email = (info.usri24_internet_identity.as_bool() && !principal.is_null()).then(|| principal.to_string().ok()).flatten();
        NetApiBufferFree(Some(buf.cast()));
        email.filter(|s| s.contains('@'))
    }
}

fn profile() -> Profile {
    use crate::dock_tray::settings::reg_text;
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    use windows::System::{User, UserPictureSize, KnownUserProperties};
    let mut name = std::env::var("USERNAME").unwrap_or_else(|_| "Account".into());
    if let Some(first) = name.get_mut(..1) { first.make_ascii_uppercase(); }
    let mut user = Profile { name, ..Default::default() };
    let Some(sid) = crate::services::frames::account_sid_string() else { return user };
    user.email = account_email(&user.name)
        .or_else(|| {
            let value = User::GetDefault().ok()?.GetPropertyAsync(&KnownUserProperties::PrincipalName().ok()?).ok()?.get().ok()?;
            let principal = value.cast::<windows::Foundation::IPropertyValue>().ok()?.GetString().ok()?.to_string();
            principal.contains('@').then_some(principal)
        })
        .unwrap_or_default();
    let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}"));
    let decode = |path: String| {
        if !std::path::Path::new(&path).is_absolute() || path.starts_with(r"\\") || std::fs::metadata(&path).ok()?.len() > 8_388_608 { return None; }
        crate::services::imaging::decode_bytes(&std::fs::read(path).ok()?, 96).ok()
    };
    user.photo = [w!("Image96"), w!("Image192"), w!("Image48"), w!("Image240"), w!("Image448")]
        .into_iter().find_map(|size| reg_text(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), size).and_then(decode))
        .or_else(|| {
            let image = User::GetDefault().ok()?.GetPictureAsync(UserPictureSize::Size64x64).ok()?.get().ok()?;
            crate::services::media::preview_bitmap(&image)
        });
    user
}

#[derive(Default)]
pub(super) struct Layout {
    pub profile: Profile,
    pub pinned: Vec<Tile>,
    pub recent: Vec<Tile>,
    pub local: Vec<Tile>,
}

#[derive(Clone)]
pub(crate) struct StartPin {
    path: String,
    pub(super) pinned: bool,
    pub(super) windows: bool,
}

impl StartPin {
    pub(crate) fn add(options: &mut DockOptions, path: &str) {
        if !pinnable(path) { return; }
        let layout = snapshot();
        let pin = Self::new(layout.as_deref(), options, path, &shortcut_app_id(path));
        if !pin.pinned { pin.toggle(options); }
    }

    pub(super) fn new(layout: Option<&Layout>, options: &DockOptions, path: &str, id: &str) -> Self {
        let native = layout.and_then(|l| Tile::find(&l.pinned, path, id));
        let path = native.unwrap_or(path);
        let hidden = options.hidden_start_pins.iter().any(|p| p.eq_ignore_ascii_case(path));
        let added = options.added_start_pins.iter().any(|p| p.eq_ignore_ascii_case(path));
        Self { path: path.to_owned(), pinned: !hidden && (native.is_some() || added), windows: native.is_some() }
    }

    pub(crate) fn toggle(self, options: &mut DockOptions) {
        options.hidden_start_pins.retain(|p| !p.eq_ignore_ascii_case(&self.path));
        options.added_start_pins.retain(|p| !p.eq_ignore_ascii_case(&self.path));
        if self.pinned && self.windows {
            options.hidden_start_pins.push(self.path);
        } else if !self.pinned && !self.windows {
            options.added_start_pins.push(self.path);
        }
    }
}

pub(super) fn pinnable(path: &str) -> bool {
    if let Some(id) = crate::dock_pins::app_id(path) {
        return crate::shell::app_id_ok(id);
    }
    let path = std::path::Path::new(path);
    path.is_absolute() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("exe"))
}

impl Layout {
    // Only arrange targets still supplied by Windows or the user's local pins.
    // New pins retain their original grouping and appear after the saved slots.
    pub(super) fn arranged(&self, added: &[String], hidden: &[String], slots: &[StartSlot]) -> Vec<Tile> {
        let mut tiles: Vec<_> = self.pinned.iter().cloned().chain(self.added(added)).collect();
        if !hidden.is_empty() { tiles.retain_mut(|t| t.visible(hidden)); }
        if slots.is_empty() { return tiles; }
        let mut available = std::collections::HashMap::new();
        for t in &tiles {
            let items = if t.children.is_empty() { std::slice::from_ref(t) } else { &t.children };
            for item in items { available.insert(item.path.to_ascii_lowercase(), item); }
        }
        let mut arranged = Vec::new();
        for slot in slots {
            let mut children: Vec<Tile> = slot.paths.iter()
                .filter_map(|p| available.remove(&p.to_ascii_lowercase()).cloned()).collect();
            if children.is_empty() { continue; }
            if let Some(label) = &slot.folder {
                arranged.push(Tile { folder_icon: slot.icon, label: label.clone(), path: String::new(), icon: None, children });
            } else {
                arranged.append(&mut children);
            }
        }
        for tile in &tiles {
            if tile.children.is_empty() {
                if available.contains_key(&tile.path.to_ascii_lowercase()) { arranged.push(tile.clone()); }
            } else {
                let mut folder = tile.clone();
                folder.children.retain(|c| available.contains_key(&c.path.to_ascii_lowercase()));
                if !folder.children.is_empty() { arranged.push(folder); }
            }
        }
        arranged
    }

    pub(super) fn added<'a>(&'a self, paths: &'a [String]) -> impl Iterator<Item = Tile> + 'a {
        paths.iter()
            .filter(move |p| pinnable(p) && Tile::find(&self.pinned, p, "").is_none())
            // The open menu can have newer pins than the background snapshot.
            .map(move |p| self.local.iter().find(|t| t.path.eq_ignore_ascii_case(p)).cloned()
                .unwrap_or_else(|| Tile::app(p.clone())))
    }
}

pub(super) fn windows_pins(data: Option<&serde_json::Value>) -> Vec<Tile> {
    let Some(list) = data.and_then(|v| v.get("pinnedList")).filter(|v| v.is_array()) else {
        // A transient shell failure is different from a successful export of zero pins.
        return snapshot().map(|l| l.pinned.clone()).unwrap_or_default();
    };
    let pinned = pinned_list(list);
    if pinned.is_empty() { return pinned; }
    group(pinned, grid().unwrap_or_default())
}

pub(super) fn load(removed: &[String], added: &[String]) -> Layout {
    let pinned = windows_pins(export().as_ref());
    let shortcuts = crate::services::search::refresh_shortcuts();
    let mut links: Vec<_> = shortcuts
        .into_iter()
        .filter_map(|e| {
            let meta = std::fs::metadata(&e.target).ok()?;
            Some((meta.created().or_else(|_| meta.modified()).ok()?, e))
        })
        .collect();
    links.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    let mut seen = std::collections::HashSet::new();
    let recent = links
        .into_iter()
        .filter(|(_, e)| !removed.iter().any(|p| p.eq_ignore_ascii_case(&e.target)))
        .filter(|(_, e)| seen.insert(e.name.to_lowercase()))
        .take(6)
        .map(|(_, e)| Tile::app(e.target))
        .collect();
    let local = added.iter().filter(|p| pinnable(p)).cloned().map(Tile::app).collect();
    Layout { pinned, recent, local, profile: profile() }
}

// Warm the first snapshot when Start becomes available. Refresh on open,
// off the window thread. Never queue workers on repeated clicks.
pub(super) static CACHE: Mutex<(Option<Arc<Layout>>, bool)> = Mutex::new((None, false));
pub(crate) fn has_snapshot() -> bool { snapshot().is_some() }
pub(super) fn snapshot() -> Option<Arc<Layout>> {
    CACHE.lock().ok()?.0.clone()
}
pub(crate) fn invalidate() {
    if let Ok(mut cache) = CACHE.lock() {
        cache.0 = None;
    }
}
pub(crate) fn refresh(sink: crate::events::EventSink, options: &DockOptions) {
    // Always acquire CACHE before NEXT. Repeated shell events during a
    // scan require only one follow-up with the latest user preferences.
    static NEXT: Mutex<Option<(Vec<String>, Vec<String>)>> = Mutex::new(None);
    let Ok(mut cache) = CACHE.lock() else { return };
    let mut request = (options.removed_recommendations.clone(), options.added_start_pins.clone());
    if cache.1 {
        if let Ok(mut pending) = NEXT.lock() { *pending = Some(request); }
        return;
    }
    cache.1 = true;
    if std::thread::Builder::new()
        .name("poni-start".into())
        .spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            loop {
                let layout = load(&request.0, &request.1);
                let Ok(mut state) = CACHE.lock() else { break };
                state.0 = Some(Arc::new(layout));
                let next = NEXT.lock().ok().and_then(|mut p| p.take());
                state.1 = next.is_some();
                drop(state);
                sink.send(crate::events::AppEvent::DockStartReady);
                let Some(next) = next else { break };
                request = next;
            }
            if com.is_ok() { unsafe { CoUninitialize(); } }
        })
        .is_err()
    {
        cache.1 = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_pins_checks_icon_pixels_and_nested_folders() {
        let icon = |value| Some(crate::gfx::ImageData::new(1, 1, vec![value, 0, 0, 255]));
        let app = Tile { label: "App".into(), path: "app.lnk".into(), icon: icon(1), children: vec![], folder_icon: Default::default() };
        let old = [Tile { label: "Group".into(), path: String::new(), icon: None, children: vec![app], folder_icon: Default::default() }];
        let mut new = old.clone();
        new[0].children[0].icon = icon(1);
        assert!(Tile::same_pins(&old, &new));
        new[0].children[0].icon = icon(2);
        assert!(!Tile::same_pins(&old, &new));
        new[0].children[0].icon = None;
        assert!(!Tile::same_pins(&old, &new));
        new[0].children[0].icon = icon(1);
        new[0].folder_icon = poni_core::settings::StartIcon::Music;
        assert!(!Tile::same_pins(&old, &new));
    }

    #[test]
    fn saved_folders_only_reorder_live_pins_and_keep_new_apps() {
        let tile = |name: &str| Tile { folder_icon: Default::default(), label: name.into(), path: name.into(), icon: None, children: vec![] };
        let layout = Layout {
            pinned: group(vec![tile("a"), tile("b"), tile("c"), tile("new")],
                vec![("Tools".into(), 2), ("C".into(), 0), ("New".into(), 0)]),
            ..Default::default()
        };
        let saved = [
            StartSlot { icon: Default::default(), folder: Some("Custom".into()), paths: vec!["C".into(), "a".into(), "removed".into()] },
            StartSlot { icon: Default::default(), folder: None, paths: vec!["c".into()] },
        ];
        let view = layout.arranged(&[], &[], &saved);
        assert_eq!(view.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Custom", "Tools", "New"]);
        assert_eq!(view[0].children.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["c", "a"]);
        assert_eq!(view[1].children[0].path, "b");
        let hidden = layout.arranged(&[], &["c".into(), "a".into()], &saved);
        assert_eq!(hidden.len(), 2);
        assert_eq!(hidden[0].label, "Tools");
        assert_eq!(layout.pinned[0].children.len(), 2);
    }

    #[test]
    fn local_start_pins_toggle_and_restore_folder_items_without_duplicates() {
        let tile = |path: &str| Tile { folder_icon: Default::default(), label: "App".into(), path: path.into(), icon: None, children: vec![] };
        let native = r"shell:AppsFolder\Tools!App";
        let local = r"C:\Apps\Editor.lnk";
        let layout = Layout {
            pinned: group(vec![tile(native)], vec![("Tools".into(), 1)]),
            local: vec![tile(local)],
            ..Default::default()
        };
        let mut options = DockOptions::default();
        StartPin::new(Some(&layout), &options, local, "").toggle(&mut options);
        assert_eq!(layout.added(&options.added_start_pins).next().unwrap().path, local);
        StartPin::new(Some(&layout), &options, native, "").toggle(&mut options);
        assert_eq!(options.hidden_start_pins, [native]);
        StartPin::new(Some(&layout), &options, r"C:\Tools.lnk", "Tools!App").toggle(&mut options);
        assert!(options.hidden_start_pins.is_empty());
        assert_eq!(options.added_start_pins, [local]);
        StartPin::new(Some(&layout), &options, r"C:\APPS\editor.lnk", "").toggle(&mut options);
        assert!(options.added_start_pins.is_empty());
        assert_eq!(layout.added(&[native.into()]).count(), 0);
    }

    #[test]
    fn hidden_pins_preserve_other_folders_and_the_original_layout() {
        let app = |path: &str| Tile {
            folder_icon: Default::default(),
            label: "Same name".into(),
            path: path.into(),
            icon: None,
            children: vec![],
        };
        let pins = group(
            vec![app("a.lnk"), app("b.lnk"), app("c.lnk"), app("d.lnk"), app("e.lnk")],
            vec![("Tools".into(), 2), ("Mail".into(), 0), ("Work".into(), 2)],
        );
        let mut view = pins.clone();
        view.retain_mut(|t| t.visible(&["A.lnk".into(), "c.lnk".into()]));
        assert_eq!(view.len(), 2);
        assert_eq!(view[0].children.len(), 1);
        assert_eq!(view[0].children[0].path, "b.lnk");
        view.retain_mut(|t| t.visible(&["b.lnk".into()]));
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].label, "Work");
        assert_eq!(view[0].children.len(), 2);
        assert_eq!(pins.len(), 3);
        assert_eq!(pins[0].children.len(), 2);
    }
    #[test]
    fn folder_counts_must_match_before_grouping() {
        let tile = Tile {
            folder_icon: Default::default(),
            label: "A".into(),
            icon: None,
            path: "a.lnk".into(),
            children: Vec::new(),
        };
        let pins = vec![tile; 4];
        let grouped = group(pins.clone(), vec![("A".into(), 0), ("Tools".into(), 2), ("B".into(), 0)]);
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[1].children.len(), 2);
        assert_eq!(grouped[2].label, "B");
        assert_eq!(group(pins, vec![("Bad".into(), 3)]).len(), 4);
    }
    #[test]
    #[ignore = "requires Windows 11 Start shell"]
    fn real_start_export() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        let v = export().expect("Start export");
        let pins = pinned_list(&v["pinnedList"]);
        assert_eq!(pins.len(), v["pinnedList"].as_array().unwrap().len());
        println!(
            "{} pins, {} with icons",
            pins.len(),
            pins.iter().filter(|t| t.icon.is_some()).count()
        );
        let total = pins.len();
        let grouped = group(pins, grid().expect("pinned grid"));
        println!(
            "{} slots, {} folders",
            grouped.len(),
            grouped.iter().filter(|t| !t.children.is_empty()).count()
        );
        assert_eq!(total, grouped.iter().map(|p| p.children.len().max(1)).sum::<usize>());
        assert!(!grouped.is_empty());
    }
}
