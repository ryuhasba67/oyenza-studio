//! Keep the shell's HMENU alive while Oyenza renders the rows and invokes a verb.
use super::*;
use dock_start::StartPin;
use windows::core::{PCSTR, PWSTR};
use windows::Win32::UI::Shell::{
    BHID_SFUIObject, IContextMenu, IContextMenu2, IContextMenu3, IShellItem, IShellItem2, SHCreateItemFromParsingName, CMF_EXTENDEDVERBS,
    CMF_NORMAL, CMINVOKECOMMANDINFO,
};

const PIN: usize = 0x7001;
pub(super) const REMOVE: usize = 0x7002;
const OPEN: usize = 0x7003;
const LOCATION: usize = 0x7004;
const START: usize = 0x7005;
const LAST: u32 = 0x6FFF;

pub(crate) struct Request {
    pub owner: HWND,
    pub dock: HWND,
    pub point: POINT,
    path: String,
    exe: String,
    id: String,
    pinned: Option<String>,
    start: Option<StartPin>,
    recent: bool,
}

pub(crate) enum Selection {
    Cancel,
    Shell,
    Pin { path: String, unpin: bool },
    Start(StartPin),
    Remove(String),
}

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Run(usize),
    Enter(u32),
    Back,
}

pub(super) struct Entry {
    pub label: String,
    pub icon: Icon,
    pub command: Option<Command>,
    pub divider: bool,
}

pub(crate) struct Commands {
    pub request: Request,
    root: Native,
    cm: Option<IContextMenu>,
    stack: Vec<HMENU>,
    pub(super) entries: Vec<Entry>,
}

// QueryContextMenu starts at 1, GetCommandString and InvokeCommand use offsets.
fn verb(cm: &IContextMenu, id: usize) -> Option<String> {
    let mut buf = [0u16; 1024];
    unsafe {
        cm.GetCommandString(
            id - 1,
            windows::Win32::UI::Shell::GCS_VERBW,
            None,
            windows::core::PSTR(buf.as_mut_ptr().cast()),
            buf.len() as u32,
        )
        .ok()?;
    }
    Some(String::from_utf16_lossy(&buf[..buf.iter().position(|&v| v == 0).unwrap_or(buf.len())]))
}

fn start_unpin(verb: &str) -> Option<bool> {
    match verb.to_ascii_lowercase().as_str() {
        "pintostartscreen" | "pintostart" | "startpin" => Some(false),
        "unpinfromstartscreen" | "unpinfromstart" | "startunpin" => Some(true),
        _ => None,
    }
}

fn start_label(name: &str) -> bool {
    matches!(name.to_lowercase().split(" (").next().unwrap_or_default(),
        "pin to start" | "unpin from start" | "ghim vào bắt đầu" | "bỏ ghim khỏi bắt đầu")
}

fn label(text: &str) -> String {
    // A single ampersand marks an accelerator. A double one is literal.
    let mut chars = text.split('\t').next().unwrap_or_default().chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c != '&' {
            out.push(c);
        } else if let Some(next) = chars.next() {
            out.push(next);
        }
    }
    out.trim().to_owned()
}

// Prefer the shell verb for localized extensions. Some handlers only supply
// the display label, sometimes with an ellipsis or a keyboard mnemonic.
fn removal_icon(text: &str) -> Option<Icon> {
    let lower = text.to_lowercase();
    let key = lower.split(" (").next()?.trim_end_matches(['.', '…', ' ']);
    match key {
        "delete" | "uninstall" | "uninstallapp" | "xóa" | "xoá" | "gỡ cài đặt" => Some(Icon::Trash),
        "remove" | "gỡ bỏ" => Some(Icon::Minus),
        s if s.starts_with("unpin") || s.starts_with("bỏ ghim") || s == "taskbarunpin" || s == "startunpin" => Some(Icon::PinFill),
        _ => None,
    }
}

fn icon(id: usize, name: &str) -> Icon {
    match id {
        REMOVE => Icon::Minus,
        LOCATION => Icon::Folder,
        _ => match name.to_ascii_lowercase().as_str() {
            s if s.starts_with("pin ") || id == PIN => Icon::Pin,
            s if s.contains("location") => Icon::Folder,
            s if s.contains("administrator") => Icon::Lock,
            "create shortcut" => Icon::Plus,
            "properties" => Icon::Sliders,
            "copy" | "copy as path" => Icon::Copy,
            "paste" | "paste shortcut" => Icon::Paste,
            "cut" => Icon::Clipboard,
            "rename" | "edit" => Icon::File,
            "undo" => Icon::Undo,
            s if s.starts_with("compress") || s.starts_with("add to archive") => Icon::Folder,
            "open new window" => Icon::AppWindow,
            s if s.starts_with("open") || id == OPEN => Icon::Open,
            _ => Icon::App,
        },
    }
}

impl Commands {
    #[cfg(test)]
    pub(super) fn check_local_start(&self, label: &str) -> StartPin {
        let entries: Vec<_> = self.entries.iter().filter(|e| start_label(&e.label)).collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].label, label);
        // Never invoke a native shell verb from a test.
        assert!(matches!(entries[0].command, Some(Command::Run(START))));
        let Selection::Start(pin) = self.invoke(START).unwrap() else { panic!("missing local Start action") };
        pin
    }

    fn current(&self) -> HMENU {
        self.stack.last().copied().unwrap_or(self.root.0)
    }

    pub(crate) fn invoke(&self, id: usize) -> Result<Selection> {
        self.request.invoke(self.cm.as_ref(), id)
    }

    // Some extensions populate their children only on WM_INITMENUPOPUP.
    // Do this outside the App borrow, just like querying and invoking verbs.
    pub(crate) fn navigate(&mut self, command: Command) {
        match command {
            Command::Back => {
                self.stack.pop();
            }
            Command::Enter(pos) => unsafe {
                let sub = GetSubMenu(self.current(), pos as i32);
                if sub.is_invalid() {
                    return;
                }
                if let Some(cm) = &self.cm {
                    let wp = WPARAM(sub.0 as usize);
                    let lp = LPARAM(pos as isize);
                    if let Ok(ext) = cm.cast::<IContextMenu3>() {
                        let mut result = windows::Win32::Foundation::LRESULT(0);
                        let _ = ext.HandleMenuMsg2(WM_INITMENUPOPUP, wp, lp, Some(&mut result));
                    } else if let Ok(ext) = cm.cast::<IContextMenu2>() {
                        let _ = ext.HandleMenuMsg(WM_INITMENUPOPUP, wp, lp);
                    }
                }
                self.stack.push(sub);
            },
            Command::Run(_) => return,
        }
        self.read();
    }

    fn read(&mut self) {
        let menu = self.current();
        self.entries.clear();
        let mut has_start = false;
        let mut divider = !self.stack.is_empty();
        if divider {
            self.entries.push(Entry {
                label: "Back".into(),
                icon: Icon::Undo,
                command: Some(Command::Back),
                divider: false,
            });
        }
        unsafe {
            let mut buf = [0u16; 1024];
            for pos in 0..GetMenuItemCount(menu) {
                buf[0] = 0;
                let mut item = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_ID | MIIM_STATE | MIIM_FTYPE | MIIM_SUBMENU | MIIM_STRING,
                    dwTypeData: PWSTR(buf.as_mut_ptr()),
                    cch: buf.len() as u32,
                    ..Default::default()
                };
                if GetMenuItemInfoW(menu, pos as u32, true, &mut item).is_err() {
                    continue;
                }
                if item.fType.contains(MFT_SEPARATOR) {
                    divider = !self.entries.is_empty();
                    continue;
                }
                let id = item.wID as usize;
                let mut name = label(&String::from_utf16_lossy(
                    &buf[..buf.iter().position(|&v| v == 0).unwrap_or(buf.len())],
                ));
                let canonical = if (1..=LAST as usize).contains(&id) && item.hSubMenu.is_invalid() {
                    self.cm.as_ref().and_then(|cm| verb(cm, id))
                } else {
                    None
                };
                if name.is_empty() {
                    // Some owner-drawn extensions only expose a canonical verb.
                    name = canonical.clone().unwrap_or_default();
                }
                if name.is_empty() {
                    continue;
                }
                if let Some(start) = &self.request.start {
                    if let Some(unpin) = canonical.as_deref().and_then(start_unpin) {
                        // Pin locally even when a desktop shell verb would report
                        // success without adding the shortcut to the Windows grid.
                        if !unpin { continue; }
                        // A local pin or hidden tile reverses the action offered by Windows.
                        if has_start || unpin != start.pinned || start.windows != start.pinned || item.fState.0 & MFS_DISABLED.0 != 0 {
                            continue;
                        }
                        has_start = true;
                    } else if item.hSubMenu.is_invalid() && canonical.as_deref().unwrap_or_default().is_empty() && start_label(&name) {
                        // Use our own command when the shell supplies only a label.
                        continue;
                    }
                    if id == PIN && !has_start {
                        self.entries.push(Entry {
                            label: if start.pinned { "Unpin from Start" } else { "Pin to Start" }.into(),
                            icon: if start.pinned { Icon::PinFill } else { Icon::Pin },
                            command: Some(Command::Run(START)),
                            divider,
                        });
                        divider = false;
                    }
                }
                let command = if item.fState.0 & MFS_DISABLED.0 != 0 {
                    None
                } else if !item.hSubMenu.is_invalid() {
                    Some(Command::Enter(pos as u32))
                } else if id == 0 || id == u32::MAX as usize {
                    None
                } else {
                    Some(Command::Run(id))
                };
                let icon = if let Some(action) = canonical.as_deref().and_then(removal_icon).or_else(|| removal_icon(&name)) {
                    action
                } else if item.fState.contains(MFS_CHECKED) {
                    Icon::Check
                } else {
                    icon(id, &name)
                };
                self.entries.push(Entry {
                    label: name,
                    icon,
                    command,
                    divider,
                });
                divider = false;
            }
        }
    }
}

struct Native(HMENU);
impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

fn shell_id(path: &str) -> String {
    if let Some(id) = crate::dock_pins::app_id(path) {
        return id.to_owned();
    }
    // The shell property handler also resolves implicit desktop shortcut IDs.
    unsafe {
        let item: Result<IShellItem2> = SHCreateItemFromParsingName(&HSTRING::from(path), None);
        if let Ok(id) = item.and_then(|item| item.GetString(&APP_ID)) {
            let value = id.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            if !value.is_empty() {
                return value;
            }
        }
    }
    shortcut_app_id(path)
}

fn matches_pin(id: &str, exe: &str, other_id: &str, other_exe: &str) -> bool {
    if !id.is_empty() && id.eq_ignore_ascii_case(other_id) {
        return true;
    }
    // Different packaged apps can share a host executable.
    !exe.is_empty() && exe.eq_ignore_ascii_case(other_exe) && !(id.contains('!') && other_id.contains('!'))
}

// Many desktop shortcuts omit an explicit AppUserModelID. AppsFolder still
// has one for them, often a known-folder GUID followed by a relative path.
// Resolve just the clicked shortcut. Never invoke a verb on a name match alone.
fn registered_app(path: &str, exe: &str) -> Option<IShellItem> {
    use windows::Win32::UI::Shell::{BHID_EnumItems, IEnumShellItems, SIGDN_NORMALDISPLAY};
    fn take(p: PWSTR) -> Option<String> {
        unsafe {
            let text = p.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast()));
            text
        }
    }
    if exe.is_empty() {
        return None;
    }
    let label = crate::dock_pins::display_name(path).unwrap_or_else(|| name_of(path));
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None).ok()?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
        for _ in 0..2048 {
            let mut entry = [None];
            let mut count = 0;
            items.Next(&mut entry, Some(&mut count)).ok()?;
            let item = entry[0].take()?;
            let Some(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take) else {
                continue;
            };
            if !clean_label(&label).eq_ignore_ascii_case(clean_label(&name)) {
                continue;
            }
            let Some(id) = item.cast::<IShellItem2>().and_then(|i| i.GetString(&APP_ID)).ok().and_then(take) else {
                continue;
            };
            if crate::dock_pins::program_of_app(&id).is_some_and(|p| p.eq_ignore_ascii_case(exe)) {
                return Some(item);
            }
        }
    }
    None
}

impl Request {
    pub(super) fn new(d: &DockWindow, owner: HWND, path: &str, recent: bool, point: POINT) -> Self {
        let id = shell_id(path);
        let start = dock_start::pinnable(path).then(|| {
            let layout = d.menu.as_ref().and_then(|m| m.start_layout()).or_else(dock_start::snapshot);
            StartPin::new(layout.as_deref(), &d.options, path, &id)
        });
        let exe = target(path);
        let pinned = d
            .pins
            .iter()
            .find(|p| p.eq_ignore_ascii_case(path))
            .or_else(|| {
                d.pins.iter().find(|p| {
                    if let Some(app) = d.items.iter().find(|a| a.button == Button::App && a.pinned && a.path == **p) {
                        matches_pin(&id, &exe, &app.app_id, &app.exe)
                    } else {
                        // Running-only mode can hide a perfectly valid pin.
                        matches_pin(&id, &exe, &shell_id(p), &target(p))
                    }
                })
            })
            .cloned();
        Self {
            owner,
            dock: d.hwnd,
            path: path.into(),
            exe,
            id,
            pinned,
            start,
            recent,
            point,
        }
    }

    fn bind(&self) -> Option<IContextMenu> {
        let bind = |path: &str| unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
            item.BindToHandler(None, &BHID_SFUIObject).ok()
        };
        if crate::dock_pins::app_id(&self.path).is_none() && crate::shell::app_id_ok(&self.id) {
            if let Some(cm) = bind(&format!("shell:AppsFolder\\{}", self.id)) {
                return Some(cm);
            }
        }
        if crate::dock_pins::app_id(&self.path).is_none() {
            if let Some(item) = registered_app(&self.path, &self.exe) {
                if let Ok(cm) = unsafe { item.BindToHandler(None, &BHID_SFUIObject) } {
                    return Some(cm);
                }
            }
        }
        bind(&self.path)
    }

    fn build(&self, extended: bool) -> Result<(Native, Option<IContextMenu>)> {
        unsafe {
            let menu = Native(CreatePopupMenu()?);
            let cm = self.bind().filter(|cm| {
                cm.QueryContextMenu(menu.0, 0, 1, LAST, if extended { CMF_EXTENDEDVERBS } else { CMF_NORMAL })
                    .is_ok()
                    && GetMenuItemCount(menu.0) > 0
            });
            if cm.is_none() {
                AppendMenuW(menu.0, MF_STRING, OPEN, w!("Open"))?;
                if std::path::Path::new(&self.path).is_absolute() {
                    AppendMenuW(menu.0, MF_STRING, LOCATION, w!("Open file location"))?;
                }
            }
            AppendMenuW(menu.0, MF_SEPARATOR, 0, None)?;
            AppendMenuW(
                menu.0,
                MF_STRING,
                PIN,
                if self.pinned.is_some() {
                    w!("Unpin from Oyenza taskbar")
                } else {
                    w!("Pin to Oyenza taskbar")
                },
            )?;
            if self.recent {
                AppendMenuW(menu.0, MF_STRING, REMOVE, w!("Remove from Recommended"))?;
            }
            Ok((menu, cm))
        }
    }

    pub(crate) fn commands(self) -> Result<Box<Commands>> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
        let (root, cm) = self.build(unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 })?;
        let mut commands = Box::new(Commands {
            request: self,
            root,
            cm,
            stack: Vec::new(),
            entries: Vec::new(),
        });
        commands.read();
        Ok(commands)
    }

    fn invoke(&self, cm: Option<&IContextMenu>, cmd: usize) -> Result<Selection> {
        unsafe {
            if !IsWindow(self.owner).as_bool() {
                return Ok(Selection::Cancel);
            }
            match cmd {
                0 => return Ok(Selection::Cancel),
                START => return Ok(self.start.clone().map_or(Selection::Cancel, Selection::Start)),
                PIN => {
                    return Ok(Selection::Pin {
                        path: self.pinned.clone().unwrap_or_else(|| self.path.clone()),
                        unpin: self.pinned.is_some(),
                    })
                }
                REMOVE if self.recent => return Ok(Selection::Remove(self.path.clone())),
                OPEN => {
                    if let Some(id) = crate::dock_pins::app_id(&self.path) {
                        crate::shell::open_app(id)
                    } else {
                        crate::shell::open(&self.path)
                    }
                }
                LOCATION => crate::shell::reveal(&self.path),
                n if n <= LAST as usize => {
                    let Some(cm) = cm else { return Ok(Selection::Cancel) };
                    let info = CMINVOKECOMMANDINFO {
                        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                        hwnd: self.owner,
                        lpVerb: PCSTR((n - 1) as *const u8),
                        nShow: SW_SHOWNORMAL.0,
                        ..Default::default()
                    };
                    let canonical = verb(cm, n);
                    if let Err(e) = cm.InvokeCommand(&info) {
                        // Windows 11 may expose Start verbs but deny third-party callers.
                        if e.code() == windows::Win32::Foundation::E_ACCESSDENIED {
                            let unpin = canonical.as_deref().and_then(start_unpin);
                            if let Some(start) = self.start.as_ref().filter(|s| Some(s.pinned) == unpin) {
                                return Ok(Selection::Start(start.clone()));
                            }
                        }
                        return Err(e);
                    }
                }
                _ => return Ok(Selection::Cancel),
            }
            Ok(Selection::Shell)
        }
    }
    #[cfg(test)]
    pub(super) fn check_commands(&self) -> bool {
        let (menu, cm) = self.build(false).unwrap();
        unsafe {
            let ids: Vec<_> = (0..GetMenuItemCount(menu.0)).map(|i| GetMenuItemID(menu.0, i) as usize).collect();
            assert!(ids.contains(&PIN));
            assert_eq!(ids.contains(&REMOVE), self.recent);
            assert!(cm.is_some() || ids.contains(&OPEN));
            let mut buf = [0u16; 128];
            let names: Vec<_> = ids
                .iter()
                .map(|&id| {
                    let n = GetMenuStringW(menu.0, id as u32, Some(&mut buf), MF_BYCOMMAND);
                    String::from_utf16_lossy(&buf[..n as usize]).replace('&', "")
                })
                .filter(|s| !s.is_empty())
                .collect();
            println!("Context commands: {}", names.join(" | "));
            self.pinned.is_some()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removal_verbs_and_localized_labels() {
        for text in ["&Uninstall…", "Delete\tDel", "Gỡ cài đặt (&U)", "Xóa...", "uninstallapp"] {
            assert_eq!(removal_icon(&label(text)), Some(Icon::Trash));
        }
        for text in ["UnpinFromStartScreen", "taskbarunpin", "Bỏ ghim khỏi Bắt đầu"] {
            assert_eq!(removal_icon(text), Some(Icon::PinFill));
        }
        assert_eq!(removal_icon("Open"), None);
        assert_eq!(removal_icon("Pin to Start"), None);
    }
    #[test]
    fn only_start_verbs_can_change_local_pins() {
        assert_eq!(start_unpin("PinToStartScreen"), Some(false));
        assert_eq!(start_unpin("UnpinFromStartScreen"), Some(true));
        assert!(start_label(&label("&Pin to Start")));
        assert!(start_label(&label("Bỏ ghim khỏi Bắt đầu (&U)")));
        assert!(!start_label("Pin to taskbar"));
        for other in ["Pin to Start", "Unpin from Start", "taskbarpin", "taskbarunpin", "uninstall", ""] {
            assert_eq!(start_unpin(other), None);
        }
    }
    #[test]
    fn shell_label_keeps_literal_ampersands() {
        assert_eq!(label("Open &file location\tCtrl+O"), "Open file location");
        assert_eq!(label("A && &B"), "A & B");
    }
    #[test]
    fn identity_across_start_and_taskbar() {
        assert!(matches_pin("a", "", "A", ""));
        assert!(matches_pin("a", "C:\\app.exe", "b", "c:\\APP.exe"));
        assert!(!matches_pin("a!x", "host.exe", "b!y", "host.exe"));
        assert!(!matches_pin("", "", "", ""));
    }
}
