// Adapted from PixelPerch, Copyright (c) 2026 Rover1218 (MIT).
//! The notification area: icons apps add with `Shell_NotifyIcon`. Apps
//! send them to the first `Shell_TrayWnd` window; while our taskbar runs
//! that is ours, and every message is passed on to Windows' own.

pub mod click;
pub mod held;
pub mod host;
pub mod parse;
pub mod settings;
pub mod store;

/// A 32-bit handle from a tray message as a real one (handles are
/// sign-extended).
pub fn wide_handle(v: u32) -> isize {
    v as i32 as isize
}

/// Windows' own signs, sent as tray icons but never listed with the apps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    /// Volume, network and battery (the notch has them), and Meet Now.
    Replaced,
    /// "Microphone in use" and "location in use": always in sight, on the
    /// bar itself, while something listens.
    Privacy,
}

// {7820aeNN-23e3-4229-82c1-e41cb67d5b9c}: NN says which sign it is.
const FAMILY: u128 = 0x9c5b_7db6_1ce4_c182_4229_23e3;
const MIC: u32 = 0x7820_ae82;
const LOCATION: u32 = 0x7820_ae77;

pub const MIC_SETTINGS: &str = "ms-settings:sound-defaultinputproperties";

/// "Microphone in use".
pub fn is_mic_sign(id: parse::TrayId) -> bool {
    matches!(id, parse::TrayId::Guid(g) if g >> 32 == FAMILY && g as u32 == MIC)
}

/// The settings page a click on one of Windows' signs opens: they belong to
/// Explorer's own bar, so a click passed on to them does nothing.
pub fn sign_page(id: parse::TrayId) -> Option<&'static str> {
    (windows_sign(id) == Some(Sign::Privacy)).then(|| {
        if is_mic_sign(id) {
            MIC_SETTINGS
        } else {
            "ms-settings:privacy-location"
        }
    })
}

/// Which of Windows' own signs an icon is, if any.
pub fn windows_sign(id: parse::TrayId) -> Option<Sign> {
    let parse::TrayId::Guid(g) = id else { return None };
    if g >> 32 != FAMILY {
        return None;
    }
    match g as u32 {
        0x7820_ae73 | 0x7820_ae74 | 0x7820_ae75 | 0x7820_ae83 => Some(Sign::Replaced),
        LOCATION | MIC => Some(Sign::Privacy),
        _ => None,
    }
}

// A package upgrade changes only the version in its installation path.
pub fn stable_key(mut key: String) -> String {
    if let Some((_, tail)) = key.split_once(r"\windowsapps\") {
        if let Some((name, rest)) = tail.split_once('_') {
            if let Some((version, _)) = rest.split_once('_') {
                if version.split('.').count() == 4 && version.split('.').all(|s| s.parse::<u16>().is_ok()) {
                    let at = key.len() - tail.len() + name.len() + 1;
                    key.replace_range(at..at + version.len() + 1, "");
                }
            }
        }
    }
    key
}

// Keep absent apps in the saved order, never in the visible grid.
// Bound stale entries to two rows after uninstalls.
pub fn grid_icons<I>(icons: Vec<store::TrayIcon<I>>, slots: &mut Vec<String>) -> Vec<store::TrayIcon<I>> {
    let keys: Vec<_> = icons.iter().map(order_key).collect();
    if !keys.is_empty() && slots.len() > keys.len() + 12 {
        slots.retain(|k| keys.contains(k));
    }
    let mut cells: Vec<_> = (0..slots.len()).map(|_| None).collect();
    for (key, icon) in keys.into_iter().zip(icons) {
        if let Some(i) = slots.iter().enumerate().position(|(i,k)| *k == key && cells[i].is_none()) {
            cells[i] = Some(icon);
        } else {
            slots.push(key);
            cells.push(Some(icon));
        }
    }
    cells.into_iter().flatten().collect()
}

/// What an icon is known by in the order the person dragged the icons into:
/// its GUID, or else its program and number (its window changes each time
/// the app starts).
pub fn order_key<I>(icon: &store::TrayIcon<I>) -> String {
    match icon.id {
        parse::TrayId::Guid(g) => format!("{{{g:032x}}}"),
        parse::TrayId::Window(..) => stable_key(format!("{}|{}", icon.exe.to_lowercase(), icon.uid)),
    }
}

/// `icons` in the dragged `order`; icons not in it follow, as they came.
pub fn in_order<I>(icons: Vec<store::TrayIcon<I>>, order: &[String]) -> Vec<store::TrayIcon<I>> {
    let mut keyed: Vec<(usize, store::TrayIcon<I>)> = icons
        .into_iter()
        .map(|i| {
            let key = order_key(&i);
            (order.iter().position(|k| *k == key).unwrap_or(usize::MAX), i)
        })
        .collect();
    keyed.sort_by_key(|(at, _)| *at);
    keyed.into_iter().map(|(_, i)| i).collect()
}

/// The icons on the bar and those under "^", each in the order apps added
/// them. Hidden icons show nowhere, nor do signs the notch replaces.
pub fn split_icons<I: Clone>(
    icons: &[store::TrayIcon<I>],
    promoted: impl Fn(&store::TrayIcon<I>) -> bool,
) -> (Vec<store::TrayIcon<I>>, Vec<store::TrayIcon<I>>) {
    let visible = icons.iter().filter(|t| !t.hidden && windows_sign(t.id) != Some(Sign::Replaced));
    let (shown, more): (Vec<_>, Vec<_>) = visible
        .cloned()
        .partition(|t| windows_sign(t.id) == Some(Sign::Privacy) || promoted(t));
    (shown, more)
}

#[cfg(test)]
mod tests {
    use super::parse::TrayId;
    use super::store::TrayIcon;
    use super::*;

    fn icon(uid: u32, hidden: bool) -> TrayIcon<u8> {
        TrayIcon {
            id: TrayId::Window(1, uid),
            hwnd: 1,
            uid,
            callback: 0,
            icon: None,
            tip: String::new(),
            hidden,
            version: 0,
            exe: String::new(),
        }
    }

    #[test]
    fn hidden_grid_compacts_missing_icons_and_restores_their_order() {
        let mut slots = vec!["|9".into(), "|2".into(), "|1".into(), "|3".into(), "|7".into()];
        let mut grid = |ids: &[u32]| {
            let icons = ids.iter().map(|&uid| icon(uid, false)).collect();
            let cells = grid_icons(icons, &mut slots);
            assert_eq!(cells.len(), ids.len());
            cells.into_iter().map(|t| t.uid).collect::<Vec<_>>()
        };
        assert_eq!(grid(&[3, 2, 4]), [2, 3, 4]);
        assert!(grid(&[]).is_empty());
        assert_eq!(grid(&[4, 3, 2, 1]), [2, 1, 3, 4]);
    }

    #[test]
    fn an_icon_is_known_by_its_guid_or_its_program_and_number() {
        let by_app = TrayIcon {
            exe: "C:\\Apps\\Chat.EXE".into(),
            ..icon(7, false)
        };
        assert_eq!(order_key(&by_app), "c:\\apps\\chat.exe|7");
        // The window changes each time the app starts; the key doesn't.
        assert_eq!(
            order_key(&TrayIcon {
                id: TrayId::Window(99, 7),
                ..by_app.clone()
            }),
            order_key(&by_app)
        );
        let by_guid = TrayIcon {
            id: TrayId::Guid(0xAB),
            ..by_app
        };
        assert_eq!(order_key(&by_guid), "{000000000000000000000000000000ab}");
    }

    #[test]
    fn package_update_preserves_identity() {
        let key = |version| order_key(&TrayIcon {
            exe: format!(r"C:\Program Files\WindowsApps\JatevoLabs.OyenzaStudio_{version}_x64__2mmxvfyz6dc4y\poni.exe"),
            ..icon(1, false)
        });
        assert_eq!(key("0.2.45.0"), key("0.2.46.0"));
    }

    #[test]
    fn icons_keep_the_order_they_were_dragged_into_and_new_ones_come_last() {
        let named = |uid: u32| TrayIcon {
            exe: format!("{uid}.exe"),
            ..icon(uid, false)
        };
        let icons = vec![named(1), named(2), named(3), named(4)];
        let order = ["3.exe|3".to_string(), "gone.exe|9".into(), "1.exe|1".into()];
        let uids: Vec<u32> = in_order(icons, &order).iter().map(|i| i.uid).collect();
        assert_eq!(uids, [3, 1, 2, 4]);
    }

    #[test]
    fn mic_in_use_stays_in_sight_and_signs_the_notch_has_go() {
        let sign = |n: &str| TrayIcon {
            id: TrayId::Guid(settings::guid_from_text(&format!("{{7820ae{n}-23e3-4229-82c1-e41cb67d5b9c}}")).unwrap()),
            ..icon(1, false)
        };
        let split = |t: TrayIcon<u8>| {
            let (shown, more) = split_icons(&[t], |_| false);
            (shown.len(), more.len())
        };
        // Microphone and location in use: on the bar, whatever the settings say.
        assert_eq!((split(sign("82")), split(sign("77"))), ((1, 0), (1, 0)));
        // Volume, network and battery: the notch has them.
        assert_eq!((split(sign("73")), split(sign("74")), split(sign("75"))), ((0, 0), (0, 0), (0, 0)));
        // A click on them opens their settings; others' clicks are their own.
        assert_eq!(sign_page(sign("82").id), Some(MIC_SETTINGS));
        assert_eq!(sign_page(sign("77").id), Some("ms-settings:privacy-location"));
        assert_eq!((sign_page(sign("78").id), sign_page(icon(1, false).id)), (None, None));
        assert!(is_mic_sign(sign("82").id) && !is_mic_sign(sign("77").id));
        // "Safely remove hardware" and Windows Security are ordinary icons.
        assert_eq!((split(sign("78")), split(sign("76"))), ((0, 1), (0, 1)));
    }

    #[test]
    fn hidden_icons_show_nowhere_and_promoted_ones_sit_on_the_bar() {
        let all = [icon(1, false), icon(2, true), icon(3, false), icon(4, false)];
        let (shown, more) = split_icons(&all, |t| t.uid == 1 || t.uid == 4 || t.uid == 2);
        assert_eq!(shown.iter().map(|t| t.uid).collect::<Vec<_>>(), vec![1, 4]);
        assert_eq!(more.iter().map(|t| t.uid).collect::<Vec<_>>(), vec![3]);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl RectI {
    pub fn width(self) -> i32 {
        self.right - self.left
    }
    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
}
