use super::*;
use crate::dock_tray::{host, parse::TrayId};

unsafe extern "system" fn test_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> windows::Win32::Foundation::LRESULT {
    if msg == WM_INITMENUPOPUP {
        // Observe the real Windows menu loop and dismiss before the menu is drawn.
        unsafe {
            let active = crate::dock_tray::click::menu_active(hwnd, GetForegroundWindow());
            let _ = PostMessageW(hwnd, WM_APP + 14, WPARAM(active as usize), LPARAM(0));
            let _ = EndMenu();
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn register_test_dock() {
    // Window classes live for the process, unlike each test's COM apartment.
    static REGISTER: std::sync::Once = std::sync::Once::new();
    REGISTER.call_once(|| register(test_proc).unwrap());
}

#[test]
#[ignore = "requires a local League installation and its Windows Start shortcut"]
fn riot_league_shortcut_keeps_its_own_icon_and_launch_target() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap(); }
    let base = std::env::var("ProgramData").unwrap();
    let links = format!(r"{base}\Microsoft\Windows\Start Menu\Programs\Riot Games");
    let league = format!(r"{links}\League of Legends.lnk");
    let riot = format!(r"{links}\Riot Client.lnk");
    assert!(target(&league).ends_with("RiotClientServices.exe"));
    assert_eq!(target(&league), target(&riot));
    let tiles = dock_start::windows_pins(Some(&serde_json::json!({
        "pinnedList": [{"desktopAppLink":league}]
    })));
    assert_eq!(tiles[0].label, "League of Legends");
    assert_eq!(tiles[0].path, league);
    let icon = tiles[0].icon.as_ref().unwrap();
    let ico = format!(r"{base}\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.ico");
    assert!(icon.pixels != icon_of(&riot).unwrap().pixels, "Start showed the launcher icon");
    assert!(icon.pixels == icon_of(&ico).unwrap().pixels, "Start missed the game's icon");
    unsafe { CoUninitialize(); }
}

#[test]
#[ignore = "requires PONI_TEST_LEAGUE_UX pointing to LeagueClientUx.exe"]
fn riot_taskbar_shows_the_game_name() {
    let exe = std::env::var("PONI_TEST_LEAGUE_UX").unwrap();
    assert_eq!(app_label(&exe), "League of Legends");
    let tiles = dock_start::windows_pins(Some(&serde_json::json!({
        "pinnedList": [{"desktopAppId":exe}]
    })));
    assert_eq!(tiles[0].label, "League of Legends");
}

#[test]
fn labels_clean_up_shell_extensions() {
    assert_eq!(app_label(r"C:\missing\UnregisteredApp.exe"), "UnregisteredApp");
    assert_eq!(clean_label("  Code.EXE.lnk "), "Code");
    assert_eq!(clean_label("Hà Nội.exe"), "Hà Nội");
    assert_eq!(clean_label("Notes.exe editor"), "Notes.exe editor");
    assert_eq!(clean_label("工具"), "工具");
}

#[test]
fn centered_flyouts_clamp_only_at_the_display() {
    assert_eq!(centered(330.0, 200.0, 600.0), 230.0);
    assert_eq!(centered(20.0, 200.0, 600.0), 0.0);
    assert_eq!(centered(580.0, 200.0, 600.0), 400.0);
}

#[test]
fn magnification_falls_off_on_both_sides() {
    assert_eq!(lens(0.0, 48.0), 0.17);
    assert_eq!(lens(-48.0, 48.0), lens(48.0, 48.0));
    assert_eq!(lens(96.0, 48.0), -0.03);
    assert!(lens(12.0, 48.0) > lens(24.0, 48.0));
    assert!(lens(24.0, 48.0) > lens(48.0, 48.0));
}

#[test]
fn desktop_and_windows_are_distinct() {
    for class in ["WorkerW", "Progman", "SHELLDLL_DefView", "Shell_TrayWnd"] {
        assert!(desktop_class(class));
    }
    assert!(!desktop_class("CabinetWClass"));
    assert!(!desktop_class("Chrome_WidgetWin_1"));
}

pub(super) fn save(file: &str, mut pixels: Vec<u8>, w: i32, h: i32) {
    assert_eq!(pixels.len(), (w * h * 4) as usize);
    assert!(pixels.chunks_exact(4).any(|p| p[3] > 150));
    let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") else {
        return;
    };
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = p[3] as u32;
        if a > 0 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 / a).min(255)) as u8;
            }
        }
    }
    crate::png::save_rgba(std::path::Path::new(&dir).join(file), w as u32, h as u32, &pixels).unwrap();
}

fn shot(d: &mut DockWindow, file: &str) {
    let w = (d.size.0 * d.scale()).ceil() as i32;
    let h = (d.size.1 * d.scale()).ceil() as i32;
    d.gfx.request_capture(RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    });
    d.paint();
    save(file, d.gfx.take_capture(), w, h);
}

#[test]
#[ignore = "requires a Windows desktop, creates only hidden windows"]
fn noel_snow_tracks_the_dock_without_moving_its_buttons() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.dpi = 96;
    let opts = DockOptions {
        edge: DockEdge::Bottom, start: true, search: true, glass_blur: false, reserve_space: false,
        floating: true, follow_theme: true, start_cat: true, pins: Some(vec![]), ..Default::default()
    };
    let mut d = DockWindow::new(monitor, false, &opts).unwrap();
    d.apply_visibility(false, true, false, false);
    d.animate_hover(false);
    let card = d.card();
    let tile = d.tile(d.start_index().unwrap());
    let accent = poni_core::look::NOEL_ACCENT;
    let full = RECT { left: 0, top: 0, right: d.size.0.ceil() as i32, bottom: d.size.1.ceil() as i32 };
    let capture = |d: &mut DockWindow| {
        d.gfx.request_capture(full);
        d.paint();
        d.gfx.take_capture()
    };
    d.update_theme(accent, Theme::Classic, false);
    let normal = capture(&mut d);
    let top = card.y.floor() as usize * full.right as usize * 4;
    let cat_pixels = |pixels: &[u8], theme: Theme| {
        pixels.chunks_exact(4).enumerate().filter(|(i, px)| {
            let x = (i % full.right as usize) as f32;
            let y = (i / full.right as usize) as f32;
            x >= tile.x && x < tile.right() && y >= tile.y && y < tile.bottom()
                && match theme {
                    Theme::Noel => px[2] > 210 && px[1] < 100 && px[0] < 130,
                    Theme::Sakura => px[0] > 175 && px[1] > 175 && px[2] > 220,
                    Theme::Kuromi => px[0] > 160 && px[1] < 175 && px[2] > 140,
                    Theme::Honey => px[2] > 230 && px[1] > 175 && px[0] < 120,
                    _ => unreachable!(),
                }
        }).count()
    };
    for (theme, name) in [(Theme::Sakura, "sakura"), (Theme::Noel, "noel"), (Theme::Kuromi, "kuromi"), (Theme::Honey, "honey")] {
        d.update_theme(poni_core::look::of(theme).accent.unwrap(), theme, false);
        let themed = capture(&mut d);
        assert_eq!(card, d.card());
        assert_eq!(tile, d.tile(d.start_index().unwrap()));
        assert_ne!(normal[..top], themed[..top], "{name}");
        assert!(cat_pixels(&themed, theme) > cat_pixels(&normal, theme) + 8, "{name}");
        if matches!(theme, Theme::Honey | Theme::Kuromi) {
            // Count the large ornaments above the small hearts, stars and wax cells.
            let row = (card.y - 8.0) as usize * full.right as usize * 4;
            let mut painted = false;
            let mut ornaments = 0;
            for px in themed[row..row + full.right as usize * 4].chunks_exact(4) {
                let opaque = px[3] > 128;
                if opaque && !painted { ornaments += 1; }
                painted = opaque;
            }
            assert_eq!(ornaments, 2, "{name}");
        }
        save(&format!("{name}-taskbar.png"), themed, full.right, full.bottom);
        for (game, playing, night, state) in [(false, true, false, "music"), (true, false, false, "game"), (false, false, true, "night")] {
            d.update_cat(game, playing, night);
            d.cat.now = 1.25;
            save(&format!("{name}-{state}.png"), capture(&mut d), full.right, full.bottom);
        }
        d.update_cat(false, false, false);
    }
    d.update_theme(accent, Theme::Classic, false);
    assert_eq!(normal, capture(&mut d));
    d.options.follow_theme = false;
    d.update_theme(accent, Theme::Noel, false);
    assert!(d.season == Season::None);

    monitor.dpi = 192;
    for (edge, layout) in [(DockEdge::Bottom, "short"), (DockEdge::Top, "top")] {
        let options = DockOptions { edge, size: 32, gap: 0, ..opts.clone() };
        let mut short = DockWindow::new(monitor, false, &options).unwrap();
        short.apply_visibility(false, true, false, false);
        short.animate_hover(false);
        let start = short.tile(short.start_index().unwrap());
        for (theme, name) in [(Theme::Honey, "honey"), (Theme::Kuromi, "kuromi")] {
            short.update_theme(poni_core::look::of(theme).accent.unwrap(), theme, false);
            shot(&mut short, &format!("{name}-{layout}.png"));
            assert_eq!(short.tile(short.start_index().unwrap()), start);
        }
    }
}

#[test]
#[ignore = "requires a Windows desktop, creates only hidden windows"]
fn open_start_and_taskbar_follow_the_island_palette() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use poni_core::look;
    use dock_start::{Layout, Profile, Tile};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.dpi = 96;
    let options = DockOptions {
        start: true, search: true, follow_theme: true, glass_blur: false, opacity: 90,
        reserve_space: false, pins: Some(vec![]), ..Default::default()
    };
    let mut d = DockWindow::new(monitor, false, &options).unwrap();
    d.apply_visibility(false, true, false, false);
    d.animate_hover(false);
    let layout = Layout {
        profile: Profile { name: "Alex".into(), email: "alex@example.org".into(), photo: None },
        pinned: ["Mail", "Calculator", "Calendar"].map(|label| Tile {
            folder_icon: Default::default(), label: label.into(), path: String::new(), icon: None, children: Vec::new()
        }).to_vec(),
        recent: vec![], local: vec![],
    };
    let old = dock_start::CACHE.lock().unwrap().0.replace(std::sync::Arc::new(layout));
    let i = d.start_index().unwrap();
    let tile = d.tile(i);
    d.menu = Some(dock_menu::Menu::start(&d, i).unwrap());
    dock_start::CACHE.lock().unwrap().0 = old;
    d.menu.as_mut().unwrap().advance(false, 0.0, 1.0 / 60.0);
    for (theme, expected, name) in [
        (Theme::Honey, &look::HONEY, "honey"),
        (Theme::Kuromi, &look::KUROMI, "kuromi"),
        (Theme::Sakura, &look::SAKURA, "sakura"),
        (Theme::Noel, &look::NOEL, "noel"),
        (Theme::Minimal, &look::MINIMAL, "minimal"),
        (Theme::Diorama, look::diorama(false), "diorama-day"),
        (Theme::Diorama, look::diorama(true), "diorama-night"),
        (Theme::Glass, look::glass(false), "glass-dark"),
        (Theme::Glass, look::glass(true), "glass-light"),
        (Theme::Oyen, &look::OYEN, "oyen"),
        (Theme::Pill, &look::PILL, "pill"),
        (Theme::Classic, &look::CLASSIC, "classic"),
    ] {
        let accent = look::of(theme).accent.unwrap_or(Color::hex(0x5B9CF6));
        d.update_theme(accent, theme, expected.light);
        assert_eq!(d.accent, expected.accent.unwrap_or(accent));
        shot(&mut d, &format!("palette-{name}-bar.png"));
        let menu = d.menu.as_mut().unwrap();
        menu.capture(&format!("palette-{name}-start.png"));
        assert_eq!(menu.captured_look(), expected, "{name}");
        assert_eq!(d.gfx.look(), expected, "{name}");
        assert_eq!(d.tile(i), tile);
        if theme != Theme::Glass {
            for menu in [false, true] {
                let fill = d.surface.tint(accent, options.opacity, menu, false);
                assert_eq!(expected.paint(fill), expected.ground.with_alpha(if menu { 0.99 } else { 0.9 }), "{name}");
            }
        }
    }
    d.options.follow_theme = false;
    d.update_theme(look::HONEY_ACCENT, Theme::Honey, false);
    assert!(d.surface == Default::default() && d.season == Season::None);
    assert_eq!(d.menu.as_ref().unwrap().captured_look(), look::glass(false));
}

#[test]
#[ignore = "requires a Windows desktop, creates only hidden windows"]
fn start_and_win_x_anchors() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    for dpi in [96, 120, 144, 192] {
        monitor.dpi = dpi;
        let options = DockOptions {
            start: true,
            start_cat: dpi == 96,
            start_logo: DockStartLogo::Windows,
            search: true,
            sound: true,
            glass_blur: false,
            reserve_space: false,
            pins: Some(vec![]),
            ..Default::default()
        };
        let mut d = DockWindow::new(monitor, false, &options).unwrap();
        let i = d.start_index().unwrap();
        if dpi == 96 {
            use dock_start::{Layout, Profile, Tile};
            let tile = |label: &str| Tile { folder_icon: Default::default(), label: label.into(), path: String::new(), icon: None, children: Vec::new() };
            let mut layout = Layout {
                profile: Profile { name: "Alex".into(), email: "alex@example.org".into(), photo: None },
                pinned: ["Mail", "Calculator", "Calendar", "Camera", "Photos", "Notes"].map(tile).to_vec(),
                recent: vec![tile("Paint"), tile("Notes")],
                local: vec![],
            };
            layout.pinned[0].children = vec![tile("Notes"); 32];
            *dock_start::CACHE.lock().unwrap() = (Some(std::sync::Arc::new(layout)), false);
            crate::services::search::seed_test_apps();
            let mut menu = dock_menu::Menu::start(&d, i).unwrap();
            let dt = 1.0 / 60.0;
            menu.advance(false, 0.0, dt);
            menu.step(false);
            menu.step(false);
            menu.advance(false, dt, dt);
            menu.capture("footer.png");
            menu.point(-1, -1);
            menu.step(true);
            d.menu = Some(menu);
            d.choose_menu();
            let mut menu = d.menu.take().unwrap();
            for frame in 2..24 {
                menu.advance(true, dt * frame as f64, dt);
                if frame == 7 { menu.capture("slide.png"); }
            }
            menu.capture("apps.png");
            menu.check_scroll();
            assert!(menu.start_char('c' as u32));
            menu.advance(false, 0.5, dt);
            menu.capture("filtered.png");
            assert!(menu.back_from_apps());
            menu.advance(false, 0.6, dt);
            assert!(!menu.start_char('c' as u32));
            menu.check_hover();
            d.menu = Some(menu);
            d.choose_menu();
            let mut menu = d.menu.take().unwrap();
            assert!(menu.in_folder());
            assert!(menu.advance(true, 2.0, dt));
            for n in 1..5 { assert!(menu.advance(true, 2.0 + n as f64 * dt, dt)); }
            menu.capture("folder-opening.png");
            menu.scroll(-120);
            assert!(menu.advance(true, 2.2, dt));
            menu.advance(false, 2.3, dt);
            menu.capture("folder-scroll.png");
            assert!(menu.dismiss_folder());
            assert!(menu.advance(true, 2.4, dt));
            assert!(menu.folder_closing());
            menu.capture("folder-closing.png");
            for frame in 1..15 { menu.advance(true, 2.4 + frame as f64 * dt, dt); }
            assert!(!menu.in_folder());
            assert!(!menu.advance(true, 2.7, dt));
            // Close before the opening animation has finished, without a jump.
            d.menu = Some(menu);
            d.choose_menu();
            let mut menu = d.menu.take().unwrap();
            assert!(menu.advance(true, 2.8, dt));
            assert!(menu.dismiss_folder());
            assert!(!menu.advance(true, 2.8 + dt, dt));
            assert!(!menu.in_folder());
            *dock_start::CACHE.lock().unwrap() = (None, false);
        }
        for edge in [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right] {
            d.edge = edge;
            d.layout();
            assert_ne!(d.tile(i).center(), d.card().center());
            dock_menu::Menu::start(&d, i).unwrap().check_placement(&d);
            // Follow WM_RBUTTONUP through hit testing and the dock's lens reset.
            let icon = d.tile(i).center();
            let hit = d.item_at((icon.x * d.scale()).round() as i32, (icon.y * d.scale()).round() as i32);
            assert_eq!(hit, Some(i));
            d.menu(hit);
            let mut menu = d.menu.take().unwrap();
            assert!(!menu.is_start());
            menu.check_placement(&d);
            let mut bounds = RECT::default();
            unsafe { GetWindowRect(menu.hwnd, &mut bounds).unwrap() };
            let screen = d.monitor.rect;
            let (origin, end, low, high, center) = if d.vertical() {
                (bounds.top, bounds.bottom, screen.top, screen.bottom, d.at.1 + (icon.y * d.scale()) as i32)
            } else {
                (bounds.left, bounds.right, screen.left, screen.right, d.at.0 + (icon.x * d.scale()) as i32)
            };
            let size = end - origin;
            assert_eq!(origin, (center - size / 2).clamp(low, high - size), "{edge:?} at {dpi} DPI");
            menu.check_power_placement(&d);
        }
    }
}

#[test]
#[ignore = "hidden Windows Start menu, optionally checks a real recently added shortcut"]
fn start_drags_recent_apps_and_saves_folders() {
    use dock_start::{Layout, Tile};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap(); }
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    let tile = |label: &str| Tile {
        folder_icon: Default::default(), label: label.into(), path: format!(r"C:\Apps\{label}.lnk"), icon: None, children: vec![],
    };
    let recent = if let Ok(name) = std::env::var("PONI_TEST_RECENT") {
        let links = crate::services::search::shortcuts();
        assert!(links.iter().any(|e| e.name == name));
        let layout = dock_start::load(&[], &[]);
        assert_eq!(layout.recent.first().unwrap().label, name);
        if let Ok(exe) = std::env::var("PONI_TEST_ICON_EXE") {
            assert_eq!(resolve_target(&layout.recent[0].path, true), exe);
            assert!(layout.recent[0].icon.is_some());
        }
        println!("Most recent shortcuts: {:?}", layout.recent.iter().take(2).map(|t| &t.label).collect::<Vec<_>>());
        layout.recent
    } else {
        vec![tile("AVLUninstallerMaster"), tile("Editor")]
    };
    let label = recent[0].label.clone();
    let path = recent[0].path.clone();
    for dpi in [96, 120, 144, 192] {
        monitor.dpi = dpi;
        let mut opts = DockOptions {
            start: true, reserve_space: false, glass_blur: false, pins: Some(vec![]), ..Default::default()
        };
        let mut d = DockWindow::new(monitor, false, &opts).unwrap();
        let mut data = Layout { pinned: vec![tile("One"), tile("Two"), tile("Three")], ..Default::default() };
        let publish = |layout| *dock_start::CACHE.lock().unwrap() = (Some(std::sync::Arc::new(layout)), false);
        publish(data);
        let i = d.start_index().unwrap();
        let mut m = dock_menu::Menu::start(&d, i).unwrap();
        m.advance(false, 0.0, 0.016);
        data = Layout { pinned: vec![tile("One"), tile("Two"), tile("Three")], recent: recent.clone(), ..Default::default() };
        publish(data);
        m.refresh_start(false);
        let (x,y) = m.test_tile(&label);
        if dpi == 96 { m.capture("recent.png"); }
        if let Ok(exe) = std::env::var("PONI_TEST_ICON_EXE") {
            crate::services::search::index_for_test();
            m.step(true);
            d.menu = Some(m);
            d.choose_menu();
            m = d.menu.take().unwrap();
            m.advance(false, 0.1, 0.016);
            assert!(m.accepts_start_text());
            m.paste_start(&format!("{label}.exe"));
            m.test_tile(&label);
            if dpi == 96 { m.capture("all-apps-exe.png"); }
            assert!(m.back_from_apps());
            m.advance(false, 0.2, 0.016);
            m.step(true);
            d.menu = Some(m);
            d.choose_menu();
            m = d.menu.take().unwrap();
            m.advance(false, 0.3, 0.016);
            m.paste_start(&format!("\"{exe}\""));
            m.test_tile(&format!("{label}.exe"));
            assert!(m.back_from_apps());
            m.advance(false, 0.4, 0.016);
        }
        assert!(m.begin_start_drag(x,y));
        assert!(!m.end_start_drag(x+2,y,&mut opts));
        assert!(m.begin_start_drag(x,y));
        m.move_start_drag(12,30);
        m.cancel_start_drag();
        assert!(m.cancelled_start_release());
        assert!(!m.cancelled_start_release());
        assert!(opts.start_slots.is_empty());
        d.menu = Some(m);
        let request = d.start_context(x, y).unwrap();
        let commands = request.commands().unwrap();
        let mut from_menu = opts.clone();
        commands.check_local_start("Pin to Start").toggle(&mut from_menu);
        assert_eq!(from_menu.added_start_pins, [path.clone()]);
        let drag = |d: &mut DockWindow, options: &mut DockOptions, from: &str, to: &str| {
            let m = d.menu.as_mut().unwrap();
            let (x, y) = m.test_tile(from);
            let (a, b) = m.test_tile(to);
            assert!(m.begin_start_drag(x,y));
            m.move_start_drag(a,b);
            m.advance(true, 0.5, 0.016);
            if dpi == 96 && from == label { m.capture("drag-into-folder.png"); }
            assert!(m.end_start_drag(a,b,options));
            d.sync_start_pins(options);
        };
        drag(&mut d, &mut opts, "Two", "One");
        assert_eq!(opts.start_slots[0].paths.len(), 2);
        drag(&mut d, &mut opts, &label, "Folder");
        assert_eq!(opts.start_slots[0].paths[2], path);
        assert_eq!(opts.added_start_pins, [path.clone()]);
        assert_eq!(opts.pins, Some(vec![]));
        let saved: DockOptions = serde_json::from_str(&serde_json::to_string(&opts).unwrap()).unwrap();
        d.sync_start_pins(&saved);
        let mut m = dock_menu::Menu::start(&d, i).unwrap();
        m.advance(false, 1.0, 0.016);
        let (x,y) = m.test_tile("Folder");
        m.point(x,y);
        d.menu = Some(m);
        d.choose_menu();
        let m = d.menu.as_mut().unwrap();
        m.advance(false, 1.1, 0.016);
        assert!(m.in_folder());
        if dpi == 96 { m.capture("folder-with-recent.png"); }
        m.edit_folder(1);
        m.paste_start("Discard");
        assert!(m.finish_folder_edit(false).is_none());
        m.edit_folder(2);
        m.paste_start("  Âm nhạc");
        assert!(m.start_char('!' as u32));
        assert!(m.start_char(8));
        opts.start_slots = m.finish_folder_edit(true).unwrap();
        assert_eq!(opts.start_slots[0].folder.as_deref(), Some("Âm nhạc"));
        assert_eq!(opts.start_slots[0].icon, poni_core::settings::StartIcon::Music);
        d.sync_start_pins(&opts);
        let m = d.menu.as_mut().unwrap();
        let (x,y) = m.test_tile("Âm nhạc");
        m.point(x,y);
        d.choose_menu();
        let m = d.menu.as_mut().unwrap();
        m.advance(false, 1.3, 0.016);
        assert!(m.in_folder());
        let (x,y) = m.test_tile(&label);
        let before = opts.clone();
        assert!(m.begin_start_drag(x,y));
        assert!(m.end_start_drag(-1,-1,&mut opts));
        assert_eq!(opts, before);
        let (a,b) = m.test_tile("One");
        assert!(m.begin_start_drag(x,y));
        m.move_start_drag(a,b);
        m.advance(true, 1.4, 0.016);
        if dpi == 96 { m.capture("drag-folder-order.png"); }
        assert_eq!(m.test_tile("One"), (a,b));
        assert_eq!(opts, before);
        assert!(m.end_start_drag(a,b,&mut opts));
        assert_eq!(opts.start_slots[0].paths, [path.clone(), tile("One").path, tile("Two").path]);
        let saved: DockOptions = serde_json::from_str(&serde_json::to_string(&opts).unwrap()).unwrap();
        d.sync_start_pins(&saved);
        let m = d.menu.as_mut().unwrap();
        let (x,y) = m.test_tile("Âm nhạc");
        m.point(x,y);
        d.choose_menu();
        let m = d.menu.as_mut().unwrap();
        m.advance(false, 1.5, 0.016);
        let (x,y) = m.test_tile(&label);
        let (a,_) = m.test_tile("One");
        assert!(x < a);
        assert!(m.begin_start_drag(x,y));
        assert!(m.end_start_drag(4,4,&mut opts));
        assert_eq!(opts.start_slots[0].paths.len(), 2);
        assert_eq!(opts.start_slots[1].paths, [path.clone()]);
        assert_eq!(opts.start_slots[0].icon, poni_core::settings::StartIcon::Music);
        d.sync_start_pins(&opts);
        d.menu.as_mut().unwrap().check_start_pins(4, false);
        if dpi == 96 { d.menu.as_mut().unwrap().capture("extracted.png"); }
    }
    dock_start::invalidate();
}

#[test]
#[ignore = "requires a hidden Windows menu, uses a simulated Explorer export"]
fn explorer_pins_refresh_on_first_open() {
    use dock_start::{windows_pins, Layout};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap(); }
    register_test_dock();
    let monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    let options = DockOptions {
        start: true, reserve_space: false, glass_blur: false, pins: Some(vec![]),
        added_start_pins: vec![r"C:\Windows\System32\notepad.exe".into()],
        ..Default::default()
    };
    let mut d = DockWindow::new(monitor, false, &options).unwrap();
    let publish = |pins| {
        let layout = Layout { pinned: pins, ..Default::default() };
        *dock_start::CACHE.lock().unwrap() = (Some(std::sync::Arc::new(layout)), false);
    };
    publish(vec![]);
    let mut menu = dock_menu::Menu::start(&d, d.start_index().unwrap()).unwrap();
    menu.advance(false, 0.0, 0.016);
    menu.check_start_pins(1, false);
    let export = serde_json::json!({"pinnedList": [
        {"desktopAppLink": r"%ProgramData%\Microsoft\Windows\Start Menu\Programs\Explorer Test.lnk"},
        {"desktopAppId": "Microsoft.Windows.Explorer"}
    ]});
    let pins = windows_pins(Some(&export));
    assert_eq!(pins.len(), 2);
    publish(pins);
    menu.refresh_start(true);
    menu.check_start_pins(1, false);
    menu.resume_start_refresh();
    menu.check_start_pins(3, false);
    menu.capture("explorer-first-open.png");
    publish(windows_pins(None));
    menu.refresh_start(false);
    menu.check_start_pins(3, false);
    publish(windows_pins(Some(&serde_json::json!({"pinnedList": []}))));
    menu.refresh_start(false);
    menu.check_start_pins(1, false);
    // A missing shortcut has no shell verbs, so the command must be local.
    let path = std::env::temp_dir().join("Oyenza-absent-test-shortcut.lnk");
    assert!(!path.exists());
    d.menu = Some(menu);
    for (label, count) in [("Pin to Start", 2), ("Unpin from Start", 1)] {
        let owner = d.menu.as_ref().unwrap().hwnd;
        let req = dock_context::Request::new(&d, owner, path.to_str().unwrap(), false, POINT::default());
        let commands = req.commands().unwrap();
        let mut updated = d.options.clone();
        commands.check_local_start(label).toggle(&mut updated);
        d.sync_start_pins(&updated);
        d.menu.as_mut().unwrap().check_start_pins(count, false);
        d.menu = Some(dock_menu::Menu::start(&d, d.start_index().unwrap()).unwrap());
        d.menu.as_mut().unwrap().check_start_pins(count, false);
    }
    assert_eq!(d.options.added_start_pins, options.added_start_pins);
    assert_eq!(d.options.pins, options.pins);
    dock_start::invalidate();
}

#[test]
#[ignore = "requires a Windows desktop, exercises the hidden tray on a hidden dock"]
fn hidden_items_rapid_toggle_during_close() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.dpi = 96;
    let opts = DockOptions {
        edge: DockEdge::Bottom, tray: DockTray::All, glass_blur: false,
        reserve_space: false, pins: Some(vec![]), ..Default::default()
    };
    let mut d = DockWindow::new(monitor, false, &opts).unwrap();
    d.apply_visibility(false, true, false, false);
    let tray: Vec<_> = (1..=9).map(|uid| host::Icon {
        id: TrayId::Window(7, uid), hwnd: 7, uid, callback: 0, icon: None,
        tip: "Test".into(), hidden: false, version: 0, exe: format!("Test{uid}.exe"),
    }).collect();
    d.update_tray(&tray);
    d.animate_hover(false);
    let arrow = d.items.iter().position(|it| it.button == Button::TrayOverflow).unwrap();
    let bar = d.items.len();
    let press = |d: &mut DockWindow| {
        let p = d.tile(arrow).center();
        let xy = (p.x as i32, p.y as i32);
        d.begin_press(xy.0, xy.1);
        assert_eq!(d.pressed, Some(arrow));
        xy
    };
    let click = |d: &mut DockWindow| {
        let tip = d.tray_arrow_tip();
        let (x, y) = press(d);
        assert!(d.pressing_overflow());
        assert!(matches!(d.finish_press(x, y), Action::ToggleTray));
        assert_eq!(d.tray_arrow_tip(), (-tip.0, -tip.1));
    };
    click(&mut d);
    d.animate_hover(false);
    // A second click during the fade must reverse on the very next frame.
    let mut tick = crate::clock::mono();
    for hz in [60, 144, 240] {
        let dt = 1.0 / hz as f64;
        for n in 0..16 {
            let prev = d.tray_reveal.value;
            click(&mut d);
            tick += dt;
            d.animate_at(true, tick, dt);
            let next = d.tray_reveal.value;
            if n % 2 == 0 {
                assert!(next < prev, "closing at {hz} Hz: {prev} -> {next}");
            } else {
                assert!(next > prev, "opening at {hz} Hz: {prev} -> {next}");
            }
        }
        // Nothing may play back after the last release.
        for _ in 0..hz / 4 {
            let prev = d.tray_reveal.value;
            tick += dt;
            d.animate_at(true, tick, dt);
            assert!(d.tray_reveal.value >= prev);
        }
        assert_eq!(d.tray_reveal.value, 100.0);
        // An odd burst should finish closed, without reopening on idle frames.
        for _ in 0..19 { click(&mut d); }
        for frame in 1..=hz / 3 {
            let prev = d.tray_reveal.value;
            tick += dt;
            d.animate_at(true, tick, dt);
            assert!(d.tray_reveal.value <= prev);
            if frame as f64 * dt >= 0.120 {
                assert_eq!(d.tray_reveal.value, 0.0);
                assert!(!d.tray_expanded);
            }
        }
        assert_eq!(d.tray_cache.len(), tray.len());
        assert!(d.tray_rects().is_empty());
        click(&mut d);
        d.animate_hover(false);
        assert_eq!(d.tray_rects().len(), tray.len());
        assert!(d.tray_cache.is_empty());
    }
    for edge in [DockEdge::Bottom, DockEdge::Left, DockEdge::Top, DockEdge::Right] {
        d.edge = edge;
        d.layout();
        let open_tip = match edge {
            DockEdge::Left => (-3.0, 0.0), DockEdge::Right => (3.0, 0.0),
            DockEdge::Top => (0.0, -3.0), _ => (0.0, 3.0),
        };
        assert_eq!(d.tray_arrow_tip(), open_tip);
        click(&mut d);
        let cell = d.tile(bar).center();
        assert_eq!(d.item_at(cell.x as i32, cell.y as i32), None);
        let (x, y) = press(&mut d);
        // The last frame of the close runs between mouse down and mouse up.
        d.animate_hover(false);
        d.paint();
        assert_eq!(d.bar_count(), bar);
        assert_eq!(d.positions.len(), bar);
        assert!(matches!(d.finish_press(x, y), Action::ToggleTray));
        d.animate_hover(false);
        assert_eq!(d.tray_reveal.value, 100.0);
        assert_eq!(d.items.len(), bar + tray.len());

        // Reverse direction repeatedly without waiting for a full animation.
        let dt = if d.vertical() { 1.0 / 144.0 } else { 1.0 / 60.0 };
        let mut now = crate::clock::mono();
        for _ in 0..20 {
            click(&mut d);
            now += dt;
            d.animate_at(true, now, dt);
            assert_eq!(d.bar_count(), d.positions.len());
        }
        d.animate_hover(false);
        assert_eq!(d.tray_reveal.value, 100.0);
    }
    click(&mut d);
    press(&mut d);
    let start = crate::clock::mono() + 1.0;
    for frame in 0..60 {
        if !d.animate_at(true, start + frame as f64 / 60.0, 1.0 / 60.0) { break; }
    }
    assert!(d.tray_reveal.is_settled());
    d.cancel_press();
    d.animate_hover(false);
    assert!(!d.tray_expanded);
    assert_eq!(d.items.len(), bar);
    // Two clicks before the next frame and a tray that empties on reopen.
    click(&mut d);
    assert!(!d.tray_expanded);
    click(&mut d);
    d.animate_hover(false);
    assert_eq!(d.items.len(), bar);
    let (x, y) = press(&mut d);
    d.update_tray(&[]);
    assert!(d.tray_update_pending);
    assert!(matches!(d.finish_press(x, y), Action::ToggleTray));
    d.update_tray(&[]);
    assert!(!d.tray_update_pending);
    assert!(d.tray_cache.is_empty());
    assert!(!d.tray_expanded);
    assert_eq!(d.tray_reveal.target, 0.0);
    assert_eq!(d.items.len(), d.positions.len());
    let (x, y) = press(&mut d);
    assert!(matches!(d.finish_press(x, y), Action::CheckTray));
}

#[test]
#[ignore = "uses hidden Windows layered windows"]
fn fullscreen_blocks_edge_reveal_until_alt_enter_restores_the_window() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let opts = DockOptions {
        hide: DockHide::Maximized, hide_fullscreen: true, glass_blur: false,
        start: true, pins: Some(Vec::new()), ..DockOptions::default()
    };
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.rect = RECT { left: -1920, top: -100, right: 0, bottom: 980 };
    monitor.work = RECT { bottom: 932, ..monitor.rect };
    for (dpi, hz) in [(96, 60), (120, 120), (144, 144), (192, 240)] {
        monitor.dpi = dpi;
        let mut d = DockWindow::new(monitor, false, &opts).unwrap();
        for edge in [DockEdge::Bottom, DockEdge::Left, DockEdge::Right, DockEdge::Top] {
            d.edge = edge;
            d.layout();
            d.apply_visibility(false, false, true, false);
            d.animate_hover(false);
            assert!(d.tucked && !d.hidden);
            assert_eq!(d.work, monitor.work);
            // Tests normally skip ShowWindow. Start with a real, visible
            // 3 px strip so a stale hit target would fail this check.
            unsafe {
                let _ = ShowWindow(d.hwnd, SW_SHOWNOACTIVATE);
                assert!(IsWindowVisible(d.hwnd).as_bool());
                SetWindowPos(d.hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
                let hwnd = d.hwnd;
                let topmost = || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0;
                // Alt+Enter can clear IsZoomed before or after the shell signal.
                for zoomed in [true, false, true] {
                    d.apply_visibility(false, false, zoomed, true);
                    d.raise_edge_if_covered();
                    assert!(d.hidden && !d.reveal());
                    assert!(!IsWindowVisible(d.hwnd).as_bool() && !topmost());
                }
                d.apply_visibility(false, false, true, false);
                d.animate_hover(false);
                assert!(d.auto_hide && d.tucked && !d.hidden);
                assert!(!topmost());
                d.raise_edge_if_covered();
                assert!(topmost() && GetForegroundWindow() != d.hwnd);
            }
            let mut strip = RECT::default();
            unsafe { GetWindowRect(d.hwnd, &mut strip).unwrap() };
            let m = monitor.work;
            let mut p = POINT { x: (strip.left + strip.right) / 2, y: (strip.top + strip.bottom) / 2 };
            match edge {
                DockEdge::Top => p.y = m.top,
                DockEdge::Bottom => p.y = m.bottom - 1,
                DockEdge::Left => p.x = m.left,
                _ => p.x = m.right - 1,
            }
            assert!(strip.left <= p.x && p.x < strip.right && strip.top <= p.y && p.y < strip.bottom, "{dpi} {edge:?} {strip:?}");
            assert!(d.reveal());
            let dt = 1.0 / hz as f64;
            d.animate_at(true, dt, dt);
            d.pointer_left();
            assert!(d.reveal());
            d.apply_visibility(false, false, true, false);
            d.animate_hover(false);
            d.check_pointer(p, true);
            assert!(!d.tucked && !d.hidden && d.slide.value == 0.0);
            // Enter fullscreen while hovering the revealed bar.
            d.tracking = true;
            let i = d.start_index().unwrap();
            d.pressed = Some(i);
            d.drag_target = Some(i);
            d.apply_visibility(false, false, false, true);
            assert!(d.hidden && !d.tracking && !d.reveal());
            assert!(d.pressed.is_none() && d.drag_target.is_none());
            assert!(matches!(d.finish_press(0, 0), Action::None));
            d.apply_visibility(false, false, true, false);
            assert!(d.reveal());
            d.animate_hover(false);
            d.check_pointer(POINT { x: -960, y: 440 }, true);
            d.animate_hover(false);
            assert!(d.tucked && !d.moving());
            d.apply_visibility(true, false, false, true);
            assert!(d.hidden && !d.reveal());
            d.apply_visibility(false, false, false, true);
            assert!(d.hidden && !d.reveal());
            d.apply_visibility(false, false, false, false);
            d.animate_hover(false);
            assert_eq!(d.work, monitor.work);
            assert!(!d.auto_hide && !d.hidden && !d.tucked);
        }
        d.options.hide_fullscreen = false;
        d.apply_visibility(false, false, false, true);
        assert!(!d.auto_hide && !d.hidden && !d.tucked);
        d.apply_visibility(false, false, true, true);
        assert!(d.reveal());
    }
}

#[test]
fn taskbar_volume_only_changes_glyph_at_mute_and_half_volume() {
    let icon = |level, muted| volume_icon(crate::state::VolumeState { level, muted, known: true });
    assert_eq!(icon(0.1, false), icon(0.49, false));
    assert_ne!(icon(0.49, false), icon(0.5, false));
    assert_eq!(icon(0.5, false), icon(1.0, false));
    assert_eq!(icon(0.3, true), icon(0.9, true));
    assert_ne!(icon(0.7, false), icon(0.7, true));
}

#[test]
#[ignore = "requires a Windows desktop, renders into hidden layered windows"]
fn dock_interaction_and_rendering() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
    }
    register_test_dock();
    let _ = crate::dock_preview::register(test_proc);
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.dpi = 96;
    let mut opts = DockOptions::default();
    opts.glass_blur = false;
    opts.hide = DockHide::Maximized;
    opts.edge = DockEdge::Bottom;
    opts.tray = DockTray::All;
    opts.floating = true;
    opts.gap = 10;
    opts.start = true;
    opts.search = true;
    opts.sound = true;
    opts.pins = Some(vec![
        r"C:\Windows\explorer.exe".into(),
        r"C:\Windows\System32\notepad.exe".into(),
        r"C:\Windows\System32\Taskmgr.exe".into(),
    ]);
    let mut d = DockWindow::new(monitor, false, &opts).unwrap();
    // Win+D can leave both zoomed and fullscreen flags set for the shell.
    d.apply_visibility(false, false, true, false);
    d.animate_hover(false);
    assert!(d.tucked && !d.hidden);
    d.apply_visibility(false, true, true, true);
    d.animate_hover(false);
    assert!(!d.tucked && !d.hidden && !d.auto_hide);
    // With auto-hide off, fullscreen hides the whole bar but Win still works.
    d.options.hide = DockHide::Never;
    d.apply_visibility(false, false, false, true);
    assert!(d.hidden && d.can_start());
    assert!(matches!(d.toggle_start(), Action::LoadStart));
    d.apply_visibility(false, false, false, true);
    assert!(!d.hidden && !d.tucked);
    assert!(d.menu.as_ref().unwrap().is_start());
    d.menu.as_mut().unwrap().advance(false, 0.0, 0.0);
    assert!(matches!(d.toggle_start(), Action::None));
    d.menu.as_mut().unwrap().advance(false, 0.0, 0.0);
    assert!(d.menu.take().unwrap().closed());
    d.apply_visibility(false, false, false, true);
    assert!(d.hidden && d.can_start());
    assert!(matches!(d.toggle_start(), Action::LoadStart));
    d.apply_visibility(true, false, false, true);
    assert!(d.hidden && d.menu.is_none(), "locking still dismisses Start");
    d.options.hide = DockHide::Maximized;
    d.apply_visibility(false, false, false, false);
    assert!(!d.tucked && !d.hidden);
    let tray: Vec<_> = (1..=9)
        .map(|uid| host::Icon {
            id: TrayId::Window(7, uid),
            hwnd: 7,
            uid,
            callback: 0,
            icon: None,
            tip: "Music".into(),
            hidden: false,
            version: 0,
            exe: format!("Music{uid}.exe"),
        })
        .collect();
    d.options.tray_pins.push(crate::dock_tray::order_key(&tray[0]));
    d.update_tray(&tray);
    let start_index = d.start_index().unwrap();
    assert_eq!(start_index, 0);
    assert!(d.options.start_cat);
    d.hover_changed(Some(start_index), false);
    let start_zoom = d.items[start_index].motion.zoom.value;
    assert!(start_zoom > 0.0);
    d.refresh();
    assert_eq!(d.items[start_index].motion.zoom.value, start_zoom);
    assert_eq!(d.items[start_index].motion.hot.value, 100.0);
    let arrow = d.items.iter().position(|a| a.button == Button::TrayOverflow).unwrap();
    assert!(d.items[arrow + 1].button == Button::Tray);
    assert!(d.items[arrow + 2].button == Button::Volume);
    let app = d.items.iter().position(|a| a.path.ends_with("notepad.exe")).unwrap();
    let linked = d.items[app].path.clone();
    let pinned = dock_context::Request::new(&d, d.hwnd, &linked, false, POINT::default());
    assert!(pinned.check_commands());
    let before = d.pins.clone();
    assert_eq!(d.apply_pin(linked.clone(), true).len(), before.len() - 1);
    assert!(!dock_context::Request::new(&d, d.hwnd, &linked, false, POINT::default()).check_commands());
    d.pins = before;
    let mut bin = dock_bin::Bin::new(d.hwnd);
    let (tx, rx) = std::sync::mpsc::channel();
    let sink = crate::events::EventSink::new(tx, crate::events::SendHwnd::new(d.hwnd));
    bin.refresh(sink.clone());
    let state = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    let crate::events::AppEvent::BinState(Some(full)) = state else {
        panic!("Windows bin query failed");
    };
    assert!(bin.update(Some(full), sink));
    assert!(bin.image.is_some());
    let empty = dock_bin::stock_icon(false).unwrap();
    let full = dock_bin::stock_icon(true).unwrap();
    assert_ne!(empty.pixels.as_slice(), full.pixels.as_slice());
    for (state, image, file) in [(false, empty, "bin-empty.png"), (true, full, "bin-full.png")] {
        bin.full = Some(state);
        bin.image = Some(image);
        d.update_bin(&bin);
        shot(&mut d, file);
        let mut context = dock_menu::Menu::new(&d, Some(arrow - 1)).unwrap();
        context.check_bin(state);
        if state {
            context.capture("bin-menu.png");
        }
    }
    let original = std::mem::take(&mut d.items[app].windows);
    d.check_context_actions(app, arrow - 1);
    d.items[app].windows = original;
    d.items[app].windows.push(HWND::default());
    d.items[app].name = "Notepad.exe".to_owned();
    d.items[app].motion.sync(1, false, true, false, false);
    for i in [0, 1, arrow, arrow + 1, arrow + 2] {
        d.hover_changed(Some(i), false);
        assert!(d.items[i].motion.zoom.value > 0.0);
    }
    let hit = d.tile(app);
    d.hover_changed(Some(app), false);
    assert_eq!(d.tile(app), hit);
    shot(&mut d, "hover.png");
    let mut strip: Vec<_> = (0..d.items.len()).map(|i| d.tile(i)).collect();
    let trim = d.magnify(&mut strip);
    assert!(d.items[app].motion.zoom.value > trim);
    assert!(d.items[app - 1].motion.zoom.value < 0.0);
    let mut last = 0.0;
    for (i, t) in strip.iter().enumerate() {
        if d.items[i].button != Button::App {
            continue;
        }
        let half = t.w * (1.0 + d.items[i].motion.zoom.value - trim) * 0.5;
        assert!(t.center().x - half >= last - 0.01);
        last = t.center().x + half;
    }
    d.items[app].motion.hop = 0.277;
    shot(&mut d, "launch.png");
    d.items[app].motion.hop = 0.0;
    // Exercise the real layered renderer without taking focus or driving the desktop.
    let cycles = || unsafe {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let mut n = 0;
        QueryThreadCycleTime(GetCurrentThread(), &mut n).unwrap();
        n
    };
    let start_cycles = cycles();
    let mut time = 0.0;
    let dt = 1.0 / 360.0;
    for frame in 0..180 {
        let x = (hit.center().x + (frame as f32 - 90.0) * 0.78) as i32;
        let y = hit.center().y as i32;
        d.aim(x, y, d.item_at(x, y));
        time += dt;
        d.animate_at(true, time, dt);
    }
    let sampled = cycles() - start_cycles;
    if let Some(dir) = std::env::var_os("PONI_DOCK_SHOTS") {
        std::fs::write(
            std::path::Path::new(&dir).join("cycles.txt"),
            format!(
                "180 synthetic cursor steps, hidden dock, thread cycles {sampled}, mean {}",
                sampled / 180
            ),
        )
        .unwrap();
    }
    let full = RECT {
        left: 0,
        top: 0,
        right: d.size.0.ceil() as i32,
        bottom: d.size.1.ceil() as i32,
    };
    d.gfx.request_capture(full);
    d.animate_at(true, time + dt, dt);
    let partial = d.gfx.take_capture();
    d.gfx.request_capture(full);
    d.paint();
    let reference = d.gfx.take_capture();
    assert_eq!(partial.len(), reference.len());
    let differences = partial.iter().zip(reference).filter(|(a, b)| a.abs_diff(*b) > 2).count();
    assert!(differences < 32, "partial redraw changed {differences} channels");
    d.hover_changed(None, false);
    d.items[app].motion.sync(1, true, false, true, false);
    for _ in 0..20 {
        time += dt;
        d.animate_at(true, time, dt);
    }
    shot(&mut d, "minimize.png");
    d.animate_hover(false);
    d.items[app].motion.sync(1, false, true, true, false);
    for _ in 0..20 {
        time += dt;
        d.animate_at(true, time, dt);
    }
    shot(&mut d, "restore.png");
    d.animate_hover(false);
    assert!(!d.moving());
    d.hover_changed(None, false);
    d.update_cat(false, true, false);
    let start = d.cat.now;
    for i in 1..=60 {
        assert!(d.music_tick(start + i as f64 / 30.0));
    }
    assert!(d.cat.notes.flying());
    shot(&mut d, "music.png");
    d.update_cat(true, true, false);
    assert!(!d.music_tick(start + 3.0));
    shot(&mut d, "gaming.png");
    d.update_cat(false, false, false);
    assert!(!d.music_tick(start + 4.0));
    assert!(d.items[arrow - 1].button == Button::Trash);
    d.hover_changed(Some(start_index), true);
    assert!(d.cat.wiggle > 0.0);
    for _ in 0..80 {
        time += 1.0 / 60.0;
        d.animate_at(true, time, 1.0 / 60.0);
    }
    assert!(!d.moving());
    shot(&mut d, "cat-hover.png");
    d.hover_changed(None, false);
    for hz in [60, 144, 360] {
        let dt = 1.0 / hz as f64;
        for f in 0..(hz / 4) {
            let x = (d.card().x + d.card().w * ((f as f32 * 8.0 / hz as f32) - 1.0).abs()) as i32;
            let y = d.card().center().y as i32;
            d.aim(x, y, d.item_at(x, y));
            time += dt;
            d.animate_at(true, time, dt);
            assert!(d.rim_x.value >= d.card().x - 1.0 && d.rim_x.value <= d.card().right() + 1.0);
            assert!(d.items.iter().filter(|a| a.motion.zoom.value > 0.0).count() <= 2);
            if f == hz / 16 {
                shot(&mut d, &format!("sweep-{hz}.png"));
            }
        }
        d.hover_changed(None, false);
    }
    let start_layout = dock_start::load(&[], &[]);
    let recent = start_layout.recent.first().map(|a| a.path.clone());
    if let Some(path) = recent {
        let filtered = dock_start::load(std::slice::from_ref(&path), &[]);
        assert!(filtered.recent.iter().all(|a| !a.path.eq_ignore_ascii_case(&path)));
    }
    *dock_start::CACHE.lock().unwrap() = (Some(std::sync::Arc::new(start_layout)), false);
    let accent = Color::hex(0x5B9CF6);
    d.glass = Some(crate::dock_glass::Glass::new().unwrap());
    d.update_theme(accent, Theme::Glass, false);
    assert!(d.glass.is_some());
    shot(&mut d, "glass-dock.png");
    let mut start_menu = dock_menu::Menu::start(&d, start_index).unwrap();
    start_menu.check_placement(&d);
    for _ in 0..40 {
        time += 1.0 / 144.0;
        start_menu.advance(true, time, 1.0 / 144.0);
    }
    assert!(!start_menu.advance(true, time, 1.0 / 144.0));
    start_menu.capture("start.png");
    start_menu.check_hover();
    start_menu.point(-1, -1);
    start_menu.step(false);
    d.menu = Some(start_menu);
    d.choose_menu();
    start_menu = d.menu.take().unwrap();
    start_menu.capture("start-power.png");
    assert!(start_menu.dismiss_popup());
    start_menu.point(-1, -1);
    if let Some((i, folder)) = dock_start::snapshot()
        .unwrap()
        .pinned
        .iter()
        .enumerate()
        .find(|(_, p)| !p.children.is_empty())
    {
        for _ in 0..i + 2 {
            start_menu.step(true);
        }
        d.menu = Some(start_menu);
        d.choose_menu();
        start_menu = d.menu.take().unwrap();
        start_menu.advance(false, time, dt);
        start_menu.capture("folder.png");
        // The folder header also has focusable buttons. Target the app itself.
        let (x, y) = start_menu.test_tile(&folder.children[0].label);
        start_menu.point(x, y);
        start_menu.advance(false, time, dt);
        start_menu.capture("start-hover.png");
        d.menu = Some(start_menu);
        let request = d.start_context(x, y).unwrap();
        request.check_commands();
        let commands = request.commands().unwrap();
        assert!(commands.entries.iter().any(|e| e.label.contains("Oyenza taskbar")));
        d.show_context(commands).unwrap();
        let root = d.menu.as_mut().unwrap();
        root.check_glass(true, false);
        let child = root.child.as_mut().unwrap();
        child.check_row_hits();
        child.step(true);
        child.capture("folder-context.png");
        d.update_theme(accent, Theme::Glass, true);
        let root = d.menu.as_mut().unwrap();
        root.check_glass(true, true);
        root.capture("light-folder.png");
        root.child.as_mut().unwrap().capture("light-context.png");
        d.update_theme(accent, Theme::Classic, true);
        d.menu.as_ref().unwrap().check_glass(false, false);
        d.update_theme(accent, Theme::Glass, false);
        d.menu.as_mut().unwrap().child = None;
        start_menu = d.menu.take().unwrap();
        assert!(start_menu.in_folder());
        start_menu.point(14, 14);
        assert!(start_menu.click_outside_popup(14, 14));
        assert!(start_menu.advance(true, time, dt));
        start_menu.advance(false, time + dt, dt);
        assert!(!start_menu.in_folder());
        start_menu.capture("folder-dismissed.png");
        // Simulate Windows refusing the unpin without changing any real pins.
        let layout = dock_start::snapshot().unwrap();
        let count = layout.pinned.iter().map(|p| p.children.len().max(1)).sum::<usize>();
        let hidden = layout.pinned[i].children[0].path.clone();
        start_menu.check_start_pins(count, false);
        d.menu = Some(start_menu);
        let mut options = d.options.clone();
        options.hidden_start_pins.push(hidden);
        d.sync_start_pins(&options);
        let view = d.menu.as_mut().unwrap();
        view.check_start_pins(count - 1, true);
        view.loaded();
        view.check_start_pins(count - 1, true);
        view.capture("start-unpinned.png");
        d.menu = Some(dock_menu::Menu::start(&d, start_index).unwrap());
        d.menu.as_mut().unwrap().check_start_pins(count - 1, true);
        assert!(matches!(d.choose_menu(), Action::RestoreStartPins));
        options.hidden_start_pins.clear();
        d.sync_start_pins(&options);
        start_menu = d.menu.take().unwrap();
        start_menu.check_start_pins(count, false);
        start_menu.advance(false, time, dt);
    }
    start_menu.scroll(-1200);
    start_menu.advance(false, time, dt);
    start_menu.capture("start-bottom.png");
    if start_menu.select_recommended() {
        d.menu = Some(start_menu);
        let request = d.start_context(24, 64).unwrap();
        request.check_commands();
        let commands = request.commands().unwrap();
        assert!(commands.entries.iter().any(|e| e.label == "Remove from Recommended"));
        d.show_context(commands).unwrap();
        let child = d.menu.as_mut().unwrap().child.as_mut().unwrap();
        child.check_row_hits();
        child.step(false);
        child.capture("recommended-context.png");
        let Action::WindowsCommand(commands, dock_context::Command::Run(id)) = d.choose_menu() else {
            panic!("missing recommended command")
        };
        assert_eq!(id, dock_context::REMOVE);
        assert!(matches!(commands.invoke(id).unwrap(), dock_context::Selection::Remove(_)));
        start_menu = d.menu.take().unwrap();
    }
    start_menu.toggle();
    for _ in 0..40 {
        time += 1.0 / 144.0;
        start_menu.advance(true, time, 1.0 / 144.0);
    }
    assert!(start_menu.closed());
    drop(start_menu);
    d.auto_hide = true;
    d.pointer_left();
    d.animate_hover(false);
    assert!(d.tucked);
    assert!(matches!(d.toggle_start(), Action::LoadStart));
    assert!(!d.tucked);
    assert!(d.menu.as_ref().unwrap().is_start());
    d.toggle_start();
    assert!(d.menu.take().unwrap().closing());
    let mut tools = dock_menu::Menu::new(&d, Some(start_index)).unwrap();
    tools.capture("winx.png");
    for _ in 0..17 {
        tools.step(true);
    }
    d.menu = Some(tools);
    d.choose_menu();
    let mut power = d.menu.take().unwrap();
    power.capture("power.png");
    power.step(true);
    d.menu = Some(power);
    d.choose_menu();
    let mut tools = d.menu.take().unwrap();
    tools.check_placement(&d);
    drop(tools);
    let mut menu = dock_menu::Menu::new(&d, Some(app)).unwrap();
    menu.step(true);
    menu.capture("app-menu.png");
    menu.step(true);
    menu.step(true);
    d.menu = Some(menu);
    let Action::WindowsMenu(request) = d.choose_menu() else {
        panic!("missing shell commands")
    };
    let mut commands = request.commands().unwrap();
    let count = commands.entries.len();
    let submenu = commands
        .entries
        .iter()
        .find_map(|e| e.command.filter(|cmd| matches!(cmd, dock_context::Command::Enter(_))));
    if let Some(cmd) = submenu {
        commands.navigate(cmd);
        assert!(matches!(commands.entries[0].command, Some(dock_context::Command::Back)));
        println!("Submenu entries: {}", commands.entries.len() - 1);
        d.show_context(commands).unwrap();
        let root = d.menu.as_mut().unwrap();
        root.child.as_mut().unwrap().check_row_hits();
        root.child.as_mut().unwrap().capture("windows-submenu.png");
        assert!(root.context_arrow(false));
        let Action::WindowsCommand(mut back, dock_context::Command::Back) = d.choose_menu() else {
            panic!("missing Back")
        };
        back.navigate(dock_context::Command::Back);
        assert_eq!(back.entries.len(), count);
        commands = back;
    }
    d.show_context(commands).unwrap();
    menu = d.menu.take().unwrap();
    menu.child.as_mut().unwrap().check_row_hits();
    menu.child.as_mut().unwrap().capture("windows-options.png");
    menu.child = None;
    d.update_theme(accent, Theme::Classic, false);
    d.glass = None;
    // Both sources are our hidden test windows. A group click must open the
    // picker even when the user disabled dwell previews.
    d.items[app].windows = vec![d.hwnd, menu.hwnd];
    for (theme, color, file) in [
        (Theme::Noel, poni_core::look::NOEL_ACCENT, "noel-app-menu.png"),
        (Theme::Sakura, poni_core::look::SAKURA_ACCENT, "sakura-app-menu.png"),
        (Theme::Kuromi, poni_core::look::KUROMI_ACCENT, "kuromi-app-menu.png"),
        (Theme::Honey, poni_core::look::HONEY_ACCENT, "honey-app-menu.png"),
    ] {
        d.update_theme(color, theme, false);
        dock_menu::Menu::new(&d, Some(app)).unwrap().capture(file);
    }
    d.update_theme(accent, Theme::Classic, false);
    d.options.previews = false;
    d.hover_changed(None, false);
    shot(&mut d, "group.png");
    let x = hit.center().x as i32;
    let y = hit.center().y as i32;
    d.begin_press(x, y);
    d.finish_press(x, y);
    assert!(d.preview.is_some());
    d.preview.as_mut().unwrap().paint();
    d.preview = None;
    // Release a few pixels towards the thumbnails. A former no-op drag
    // swallowed this click even though it ended on the same button.
    d.begin_press(x, y);
    d.drag(x, y - 7);
    d.finish_press(x, y - 7);
    let bounds = d.preview.as_ref().unwrap().bounds;
    d.tracking = false;
    for x in [bounds.left + 20, bounds.right - 20] {
        d.check_pointer(POINT { x, y: bounds.top + 40 }, true);
        assert!(d.preview.is_some());
        assert_eq!(d.hover, Some(app));
    }
    let next = d.tile(start_index).center();
    d.check_pointer(POINT { x: d.at.0 + next.x as i32, y: d.at.1 + next.y as i32 }, true);
    assert!(d.preview.is_none());
    assert_eq!(d.hover, Some(start_index));
    d.hover_changed(Some(app), false);
    shot(&mut d, "group-hover.png");
    d.items[app].windows.clear();
    d.options.previews = true;
    drop(menu);
    dock_menu::Menu::new(&d, None).unwrap().capture("bar-menu.png");
    for edge in [DockEdge::Top, DockEdge::Right, DockEdge::Left, DockEdge::Bottom] {
        d.edge = edge;
        d.layout();
        let mut start_menu = dock_menu::Menu::start(&d, start_index).unwrap();
        start_menu.check_placement(&d);
        drop(start_menu);
        d.auto_hide = true;
        d.pointer_left();
        if edge == DockEdge::Bottom {
            for _ in 0..18 {
                time += dt;
                d.animate_at(true, time, dt);
            }
            assert!(d.slide.value > 0.0 && d.slide.value < 100.0);
            shot(&mut d, "slide.png");
            let before = d.slide.value;
            d.reveal();
            assert_eq!(d.slide.value, before);
            d.pointer_left();
        }
        d.animate_hover(false);
        assert!(d.tucked && d.slide.value == 100.0);
        assert!(d.reveal());
        d.animate_hover(false);
        assert!(!d.tucked && d.slide.value == 0.0);
        let old = d.tile(arrow).center();
        let anchor = (d.at.0 + old.x as i32, d.at.1 + old.y as i32);
        d.open(arrow);
        d.animate_hover(false);
        assert_eq!(d.tray_reveal.value, 100.0);
        let new = d.tile(arrow).center();
        assert_eq!((d.at.0 + new.x as i32, d.at.1 + new.y as i32), anchor);
        let panel = d.panel();
        assert!(
            (if d.vertical() {
                panel.center().y - new.y
            } else {
                panel.center().x - new.x
            })
            .abs()
                < 1.0
        );
        let hidden = d.bar_count();
        let t = d.tile(hidden).center();
        d.hover_changed(Some(hidden), false);
        if edge == DockEdge::Bottom {
            shot(&mut d, "tray.png");
        }
        d.begin_press(t.x as i32, t.y as i32);
        let dest = d.tile(arrow + 1).center();
        assert!(matches!(d.finish_press(dest.x as i32,dest.y as i32), Action::TrayOrder(_,pins,_) if pins.len()==2));
        d.open(arrow);
        d.animate_hover(false);
        assert!(!d.tray_expanded);
    }
    for dpi in [120, 144, 192] {
        let mut m = monitor;
        m.dpi = dpi;
        m.rect = RECT {
            left: -1280,
            top: -100,
            right: 0,
            bottom: 620,
        };
        m.work = m.rect;
        let mut small = DockWindow::new(m, false, &opts).unwrap();
        for edge in [DockEdge::Top, DockEdge::Right, DockEdge::Left, DockEdge::Bottom] {
            small.edge = edge;
            small.layout();
            let mut popup = dock_menu::Menu::start(&small, small.start_index().unwrap()).unwrap();
            popup.check_placement(&small);
            popup.scroll(-1200);
            popup.advance(false, time, dt);
            if dpi == 144 && edge == DockEdge::Bottom {
                popup.capture("start-150.png");
            }
        }
    }
    let before = d.card().w;
    d.items[app].motion.close();
    for _ in 0..30 {
        time += dt;
        d.animate_at(true, time, dt);
    }
    assert!(d.card().w < before);
    shot(&mut d, "close.png");
    d.animate_hover(false);
    assert_eq!(d.items.len(), arrow + 3);
    assert!(!d.moving());
    if std::env::var_os("PONI_TEST_TRAY").is_some() {
        live_close_to_tray(&mut d);
    }
}

// Real Shell_NotifyIcon delivery. Use a private test icon, never a user's app.
fn live_close_to_tray(d: &mut DockWindow) {
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_STATE, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIS_HIDDEN, NOTIFYICONDATAW,
    };
    let (send, _rx) = std::sync::mpsc::channel();
    let host = host::TrayHost::start(crate::events::EventSink::new(send, crate::events::SendHwnd::new(HWND::default()))).unwrap();
    let mut icon = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: d.hwnd,
        uID: 96,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_STATE,
        uCallbackMessage: WM_APP + 13,
        hIcon: unsafe { LoadIconW(None, IDI_INFORMATION).unwrap() },
        dwState: NIS_HIDDEN,
        dwStateMask: NIS_HIDDEN,
        ..Default::default()
    };
    let id = TrayId::Window(d.hwnd.0 as usize as u32, 96);
    host.ensure_first();
    assert!(unsafe { Shell_NotifyIconW(NIM_ADD, &icon) }.as_bool());
    let hidden = host.snapshot();
    icon.dwState = Default::default();
    icon.uFlags = NIF_STATE;
    host.ensure_first();
    let unhidden = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) };
    let visible = host.snapshot();
    icon.hIcon = unsafe { LoadIconW(None, IDI_WARNING).unwrap() };
    icon.uFlags = NIF_ICON;
    host.ensure_first();
    let switched = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) };
    let updated = host.snapshot();
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
    }
    assert!(unhidden.as_bool() && switched.as_bool());
    assert!(!host.snapshot().iter().any(|t| t.id == id));
    drop(host);
    d.update_tray(&hidden);
    assert!(!d.tray_more.iter().any(|t| t.id == id));
    d.update_tray(&visible);
    let app = d.tray_more.iter().find(|t| t.id == id).unwrap();
    d.options.tray_pins.push(crate::dock_tray::order_key(app));
    d.update_tray(&visible);
    let image = |dock: &DockWindow| {
        dock.items
            .iter()
            .find(|it| it.tray.as_ref().is_some_and(|t| t.id == id))
            .unwrap()
            .icon
            .clone()
            .unwrap()
    };
    let before = image(d);
    // The icon belongs to this hidden test window. Verify actual message
    // delivery without opening a third-party application's menu.
    let index = d.items.iter().position(|it| it.tray.as_ref().is_some_and(|t| t.id == id)).unwrap();
    let test_icon = d.items[index].tray.as_ref().unwrap();
    let messages = crate::dock_tray::click::callback_messages(
        test_icon.version, crate::dock_tray::click::TrayClick::Right, test_icon.uid, 0, 0,
    );
    d.menu(Some(index));
    for (_, lp) in messages {
        let mut msg = MSG::default();
        assert!(unsafe { PeekMessageW(&mut msg, d.hwnd, WM_APP + 13, WM_APP + 13, PM_REMOVE) }.as_bool());
        assert_eq!(msg.lParam.0, lp);
    }
    d.update_tray(&updated);
    assert_ne!(before.pixels, image(d).pixels);
}

#[test]
#[ignore = "requires a Windows desktop, sends callbacks only to a hidden test window"]
fn hidden_items_context_keeps_grid_until_pointer_leaves_menu() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    for (edge, dpi) in [(DockEdge::Bottom, 96), (DockEdge::Top, 120), (DockEdge::Left, 144), (DockEdge::Right, 192)] {
        monitor.dpi = dpi;
        let opts = DockOptions {
            edge, tray: DockTray::All, glass_blur: false, reserve_space: false,
            pins: Some(vec![]), ..Default::default()
        };
        let mut d = DockWindow::new(monitor, false, &opts).unwrap();
        d.apply_visibility(false, true, false, false);
        let hwnd = d.hwnd.0 as usize as u32;
        let tray: Vec<_> = (1..=8).map(|uid| host::Icon {
            id: TrayId::Window(hwnd, uid), hwnd, uid, callback: WM_APP + 13, icon: None,
            tip: format!("Test {uid}"), hidden: false, version: 4, exe: format!("Test{uid}.exe"),
        }).collect();
        d.update_tray(&tray);
        d.animate_hover(false);
        let arrow = d.items.iter().position(|it| it.button == Button::TrayOverflow).unwrap();
        d.open(arrow);
        d.animate_hover(false);
        let first = d.bar_count();
        let tile = d.tile(first);
        let x = (tile.center().x * d.scale()).round() as i32;
        let y = (tile.center().y * d.scale()).round() as i32;
        d.hover_changed(Some(first), false);
        d.menu_at(x, y);
        for event in [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU] {
            let mut msg = MSG::default();
            assert!(unsafe { PeekMessageW(&mut msg, d.hwnd, WM_APP + 13, WM_APP + 13, PM_REMOVE) }.as_bool());
            assert_eq!(msg.lParam.0 as u32 & 0xffff, event);
        }
        d.animate_hover(false);
        assert!(d.tray_open(), "right click collapsed the grid");
        assert_eq!(d.item_at(x, y), Some(first));
        assert!(d.hover.is_none(), "tooltip left over the context menu");
        if dpi == 96 {
            unsafe {
                let popup = CreatePopupMenu().unwrap();
                AppendMenuW(popup, MF_STRING, 1, w!("Test")).unwrap();
                let _ = PostMessageW(d.hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
                let _ = TrackPopupMenu(popup, TPM_RETURNCMD, 0, 0, 0, d.hwnd, None);
                DestroyMenu(popup).unwrap();
                let mut msg = MSG::default();
                assert!(PeekMessageW(&mut msg, d.hwnd, WM_APP + 14, WM_APP + 14, PM_REMOVE).as_bool());
                assert_eq!(msg.wParam.0, 1, "did not detect the native menu loop");
            }
            assert!(!crate::dock_tray::click::menu_active(d.hwnd, unsafe { GetForegroundWindow() }));
        }
        d.auto_hide = true;
        d.check_pointer(POINT { x: d.at.0 - 50, y: d.at.1 - 50 }, false);
        assert!(d.tray_open() && !d.tucked, "crossing to the menu hid the dock");
        d.end_tray_menu();
        assert!(d.tray_open());
        d.begin_press(x, y);
        d.finish_press(x, y);
        assert!(!d.tray_open(), "normal activation still dismisses the grid");
        d.animate_hover(false);
        d.open(arrow);
        d.animate_hover(false);
        d.menu_at(x, y);
        d.end_tray_menu();
        d.check_pointer(POINT { x: d.at.0 - 50, y: d.at.1 - 50 }, false);
        assert!(!d.tray_open() && d.tucked, "leaving after dismissal must hide the dock");
    }
}

#[test]
#[ignore = "requires a Windows desktop, exercises the grid on a hidden window"]
fn hidden_items_compact_slots_and_cancel_outside() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    register_test_dock();
    let mut monitor = crate::window::pick_monitor(poni_core::settings::MonitorChoice::Primary);
    monitor.dpi = 96;
    let opts = DockOptions {
        edge: DockEdge::Bottom, tray: DockTray::All, glass_blur: false,
        reserve_space: false, pins: Some(vec![]), ..Default::default()
    };
    let mut d = DockWindow::new(monitor, false, &opts).unwrap();
    d.apply_visibility(false, true, false, false);
    let tray: Vec<_> = (1..=9).map(|uid| host::Icon {
        id: TrayId::Window(7, uid), hwnd: 7, uid, callback: 0, icon: None,
        tip: "Test".into(), hidden: false, version: 0, exe: format!("Test{uid}.exe"),
    }).collect();
    d.update_tray(&tray);
    d.animate_hover(false);
    let arrow = d.items.iter().position(|it| it.button == Button::TrayOverflow).unwrap();

    d.open(arrow);
    d.animate_hover(false);
    let first = d.bar_count();
    let xy = d.tile(first).center();
    d.begin_press(xy.x as i32, xy.y as i32);
    assert!(matches!(d.finish_press(xy.x as i32 + 6, xy.y as i32), Action::CheckTray),
        "small movement inside the same icon swallowed the click");
    d.begin_press(xy.x as i32, xy.y as i32);
    assert!(matches!(d.finish_press(-300, -300), Action::None), "outside drop pinned an icon");
    let before = d.tile(first+2);
    d.begin_press(xy.x as i32, xy.y as i32);
    d.drag(before.center().x as i32, before.center().y as i32);
    let mut rects: Vec<_> = (0..d.items.len()).map(|i| d.tile(i)).collect();
    let (from, target, _) = d.preview_drag(&mut rects).unwrap();
    assert_eq!((from, target), (first, before));
    assert_eq!(rects[first + 1], d.tile(first));
    assert_eq!(d.tile(first+2), before);
    d.animate_hover(false);
    shot(&mut d, "drag-tray.png");
    d.dismiss_tray();
    d.animate_hover(false);
    assert!(!d.tray_expanded && d.pressed.is_none() && !d.moving());
    d.open(arrow);
    d.animate_hover(false);
    d.update_tray(&tray[1..]);
    let third = d.items.iter().position(|it| it.tray.as_ref().is_some_and(|t| t.uid == 3)).unwrap();
    assert_eq!(third, first + 1);
    assert_eq!(d.item_at(xy.x as i32, xy.y as i32), Some(first));
    assert_eq!(d.items[first].tray.as_ref().unwrap().uid, 2);
    let Action::TrayOrder(order, pins, slots) = d.reorder(third, first) else { panic!() };
    d.sync_tray_order(&order, &pins, &slots);
    d.options = serde_json::from_str(&serde_json::to_string(&d.options).unwrap()).unwrap();
    d.update_tray(&tray[1..]);
    assert_eq!(d.items[first].tray.as_ref().unwrap().uid, 3);
    d.update_tray(&tray);
    assert_eq!(d.items[first].tray.as_ref().unwrap().uid, 1);
    assert_eq!(d.items[first + 1].tray.as_ref().unwrap().uid, 3);
    d.update_tray(&tray[1..]);
    let Action::TrayOrder(order, pins, slots) = d.reorder(first, first + 4) else { panic!() };
    d.sync_tray_order(&order, &pins, &slots);
    d.update_tray(&tray[1..]);
    assert_eq!(d.items[first + 4].tray.as_ref().unwrap().uid, 3);
    let Action::TrayOrder(order, pins, slots) = d.reorder(first + 4, arrow) else { panic!() };
    d.sync_tray_order(&order, &pins, &slots);
    d.update_tray(&tray);
    assert_eq!(d.tray_shown[0].uid, 3);
    assert_eq!(d.tray_more.len(), 8);
    assert!(!slots.contains(&crate::dock_tray::order_key(&tray[2])));
}
