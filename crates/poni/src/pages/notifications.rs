//! The bell shows Windows notifications in a bounded scrolling viewport.
//! Advanced settings owns listener permissions and pop-up filters.
use crate::commands::{Command, NotifyCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::pages::settings::switch_row;
use crate::state::{AppState, InlineAction, Notice, NoticeAction, NotifyAccess};
use poni_core::notifications::{self, NotificationSettings, Seen};
use crate::ui::{wid, wid_n, PillStyle, Ui, PILL_GAP, PILL_SMALL};
use poni_core::geom::{palette, Color, Point, Rect};

const HEAD_H: f32 = 44.0;
/// The bell's disc, and the text column right of it.
const DISC: f32 = 36.0;
const TEXT_X: f32 = 48.0;
const RULE_Y: f32 = 54.0;
const LABELS_Y: f32 = 62.0;
const ROWS_Y: f32 = 80.0;
const ROW_H: f32 = 28.0;
const COL_GAP: f32 = 24.0;
/// The apps listed at most: with the rows above, the page stays shorter than
/// the System page (256), so the window keeps its size.
/// Rows the right column takes (who it's from, the message), and the note
/// that stands in for an empty list.
const MIN_ROWS: usize = 3;

/// The island's notice for one notification (None: it has no words): who
/// it's from and the message, or Show for what the person keeps hidden, as
/// in a Money in notice; Open, or a click on it, opens the app.
pub fn message_notice(id: u32, seen: &Seen, choices: &NotificationSettings, accent: Color, now: f64) -> Option<Notice> {
    let said = notifications::compose(seen, choices.who, choices.text)?;
    Some(Notice {
        icon: Icon::Message,
        color: notifications::color(&seen.app_id, &seen.app).unwrap_or(accent),
        title: said.title,
        title_dim: said.title_dim,
        subtitle: said.subtitle,
        until: now + notifications::NOTICE_S,
        action: Some(NoticeAction::OpenNotification(id)),
        inline: Some(if said.reveal.is_some() { InlineAction::ShowAmount } else { InlineAction::Open }),
        reveal: said.reveal,
    })
}

pub fn settings_height(st: &AppState) -> f32 {
    ROWS_Y + st.settings.notifications.apps.len().max(MIN_ROWS) as f32 * ROW_H
}

/// A button beside the line: its label, what it asks for, and whether it
/// is the one to press (the accent's colour).
type Button = (&'static str, NotifyCmd, bool);

const SETTINGS: Button = ("Windows settings", NotifyCmd::OpenWindowsSettings, false);

/// What the line under the title says, and the buttons beside it (right to left).
fn access_look(access: NotifyAccess) -> (&'static str, Vec<Button>) {
    match access {
        NotifyAccess::Unknown => ("Checking with Windows\u{2026}", vec![]),
        NotifyAccess::NoPackage => ("Install Oyenza Studio with Setup to read Windows notifications.", vec![]),
        NotifyAccess::Ask => ("Windows asks you once before the island can read notifications.", vec![("Allow", NotifyCmd::Ask, true)]),
        NotifyAccess::Asking => ("Answer Windows' question to go on.", vec![]),
        NotifyAccess::Unanswered => ("Windows got no answer. Ask again, or turn it on in Windows' settings.", vec![("Ask again", NotifyCmd::Ask, true), SETTINGS]),
        NotifyAccess::Denied => ("Turned off for Oyenza Studio in Windows' settings.", vec![SETTINGS]),
        NotifyAccess::Allowed => ("On. New ones from the apps you pick show on the island.", vec![]),
        NotifyAccess::Failed => ("Windows didn't let the island listen. Switch it off and on in Settings.", vec![]),
    }
}

pub fn notice_icon(st: &AppState, notice: &Notice) -> Option<crate::gfx::Image> {
    let Some(NoticeAction::OpenNotification(id)) = &notice.action else { return None };
    let (_, seen, image) = st.recent_notifications.iter().find(|entry| entry.0 == *id)?;
    image.clone().or_else(|| app_icon(st, &seen.app_id))
}

fn app_icon(st: &AppState, id: &str) -> Option<crate::gfx::Image> {
    st.recent_notifications.iter().find_map(|(_, seen, image)| {
        if seen.app_id == id { image.clone() } else { None }
    }).or_else(|| crate::dock_host::app_icon(&format!("shell:AppsFolder\\{id}")))
}

pub fn height(st: &AppState) -> f32 {
    (36.0 + 48.0 * st.recent_notifications.len() as f32).clamp(96.0, 228.0)
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    if st.recent_notifications.is_empty() {
        let hint = if !st.notify_can { "Install the Notifications edition (MSIX) to receive messages." }
            else if st.notify_access != NotifyAccess::Allowed { "Allow access in Advanced settings → Notifications." }
            else { "No recent notifications" };
        ui.c.icon(Icon::Bell, Rect::new(area.center().x - 11.0, area.y + 18.0, 22.0, 22.0), st.accent);
        ui.c.text(hint, Rect::new(area.x, area.y + 46.0, area.w, 30.0), &TextStyle::footnote().center().color(palette::TEXT_DIM));
        st.ui.notification_scroll = 0.0;
        st.ui.notification_motion = Default::default();
        return;
    }
    let count = st.recent_notifications.len();
    let clear = Rect::new(area.right() - 96.0, area.y, 96.0, PILL_SMALL);
    ui.c.text(&format!("Notifications  ·  {count}"), Rect::new(area.x + 4.0, area.y, area.w - clear.w - 10.0, clear.h),
        &TextStyle::body().weight(Weight::Semibold));
    let resp = ui.pill(wid("noti.clear"), clear, "Clear all", Some(Icon::Trash), PillStyle::Utility);
    if resp.hovered { super::action_tip(ui, clear, "Clear all in Oyenza and Windows (Win+N)"); }
    if resp.clicked {
        st.cmd(Command::Notify(NotifyCmd::Clear));
    }
    let list = Rect::new(area.x, area.y + 36.0, area.w, (area.h - 36.0).max(0.0));
    let max = (count as f32 * 48.0 - list.h).max(0.0);
    let target = (st.ui.notification_scroll - ui.wheel_in(list) * 48.0).clamp(0.0, max);
    st.ui.notification_scroll = target;
    let offset = st.ui.notification_motion.offset(ui, target, max, ui.input.still);
    let mut open = None;
    ui.c.clip(list);
    let choices = &st.settings.notifications;
    for (i, (id, seen, image)) in st.recent_notifications.iter().enumerate().skip((offset / 48.0) as usize) {
        let r = Rect::new(list.x, list.y + i as f32 * 48.0 - offset, list.w - if max > 0.0 { 7.0 } else { 0.0 }, 44.0);
        if r.y >= list.bottom() { break; }
        if r.bottom() <= list.y { continue; }
        let y = r.y.max(list.y);
        let hit = Rect::new(r.x, y, r.w, r.bottom().min(list.bottom()) - y);
        let (resp, fx) = ui.action(wid_n("recent", *id as u64), hit);
        ui.c.fill_rrect(fx.surface(r), 11.0, fx.tint(palette::SURFACE_HOVER, st.accent.with_alpha(0.15), st.accent.with_alpha(0.24)));
        let icon = fx.icon(Rect::new(r.x + 10.0, r.y + 8.0, 28.0, 28.0));
        if let Some(image) = image.clone().or_else(|| app_icon(st, &seen.app_id)) { ui.c.image(&image, icon, 6.0); }
        else { ui.c.icon(Icon::Message, icon.inset(4.0, 4.0), st.accent); }
        let said = notifications::compose(seen, choices.who, choices.text);
        let title = match &said {
            Some(s) if !s.title_dim.is_empty() => format!("{}  ·  {}", s.title, s.title_dim),
            Some(s) => s.title.clone(),
            None => seen.app.clone(),
        };
        let body = said.as_ref().map_or("", |s| s.subtitle.as_str());
        ui.c.text(&title, Rect::new(r.x + 50.0, r.y + 3.0, r.w - 64.0, 20.0), &TextStyle::body().weight(Weight::Semibold));
        ui.c.text(body, Rect::new(r.x + 50.0, r.y + 23.0, r.w - 64.0, 17.0), &TextStyle::footnote().color(palette::TEXT_DIM));
        if resp.clicked { open = Some(*id); }
    }
    if max > 0.0 {
        let k = list.h / (list.h + max);
        let h = (list.h * k).max(14.0).min(list.h);
        ui.c.fill_rrect(Rect::new(list.right() - 3.0, list.y + offset / max * (list.h - h), 2.0, h), 1.0, palette::TEXT_FAINT);
    }
    ui.c.unclip();
    if let Some(id) = open { st.cmd(Command::Notify(NotifyCmd::Open(id))); }
}

pub fn draw_settings(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let accent = st.accent;
    let head = Rect::new(area.x, area.y, area.w, HEAD_H);
    let cy = head.center().y;
    let c = Point::new(head.x + DISC / 2.0, cy);
    ui.c.fill_circle(c, DISC / 2.0, accent.with_alpha(0.22));
    ui.c.icon(Icon::Bell, Rect::from_center(c, 20.0, 20.0), accent);
    if !st.notify_can {
        ui.c.text("Notifications", Rect::new(head.x + TEXT_X, head.y, head.w - TEXT_X, head.h), &TextStyle::headline());
        ui.c.text("Install the Notifications edition (MSIX) and allow notification access to see messages and app badges here.", Rect::new(area.x, head.bottom() + 8.0, area.w, 44.0), &TextStyle::body().color(palette::TEXT_DIM).wrap());
        if ui.pill(wid("notify.windows"), Rect::new(area.x, head.bottom() + 60.0, 174.0, 30.0), "Windows notifications", None, PillStyle::Utility).clicked {
            let _ = std::process::Command::new("explorer.exe").arg("ms-settings:notifications").spawn();
        }
        return;
    }
    let (line, buttons) = access_look(st.notify_access);
    let mut right = head.right();
    for (i, (label, cmd, primary)) in buttons.into_iter().enumerate() {
        let w = ui.pill_width(label, false, true);
        let b = Rect::new(right - w, cy - PILL_SMALL / 2.0, w, PILL_SMALL);
        let style = if primary { PillStyle::Primary(accent) } else { PillStyle::Utility };
        if ui.pill(wid_n("notify.access", i as u64), b, label, None, style).clicked {
            if cmd == NotifyCmd::Ask {
                st.notify_access = NotifyAccess::Asking;
            }
            st.cmd(Command::Notify(cmd));
        }
        right = b.x - PILL_GAP;
    }
    let right = if right < head.right() { right - 16.0 + PILL_GAP } else { right };
    let x = head.x + TEXT_X;
    let w = (right - x).max(0.0);
    ui.c.text("Notifications", Rect::new(x, cy - 19.0, w, 20.0), &TextStyle::headline());
    let line_color = if st.notify_access == NotifyAccess::Failed { palette::ORANGE } else { palette::TEXT_DIM };
    ui.c.text(line, Rect::new(x, cy + 1.0, w, 17.0), &TextStyle::footnote().color(line_color));

    let px = 1.0 / ui.c.scale().max(0.5);
    ui.c.fill_rect(Rect::new(area.x, area.y + RULE_Y, area.w, px), Color::white(0.10));
    let col_w = ((area.w - COL_GAP) / 2.0).max(0.0);
    let cols = [area.x, area.x + col_w + COL_GAP];
    let label_st = TextStyle::caption().weight(Weight::Semibold).color(palette::TEXT_FAINT);
    ui.c.text("APPS", Rect::new(cols[0], area.y + LABELS_Y, col_w, 14.0), &label_st);
    ui.c.text("THE ISLAND SHOWS", Rect::new(cols[1], area.y + LABELS_Y, col_w, 14.0), &label_st);

    // The apps, in the order they first sent one.
    let row = |i: usize, col: usize| Rect::new(cols[col], area.y + ROWS_Y + i as f32 * ROW_H, col_w, ROW_H);
    let apps: Vec<(String, String, bool)> =
        st.settings.notifications.apps.iter().map(|a| (a.id.clone(), a.name.clone(), a.on)).collect();
    if apps.is_empty() {
        let note = "Notifications appear automatically. Turn off individual apps here.";
        let r = Rect::new(cols[0], area.y + ROWS_Y + 4.0, col_w, MIN_ROWS as f32 * ROW_H - 4.0);
        ui.c.text(note, r, &TextStyle::footnote().color(palette::TEXT_DIM).wrap().top());
    }
    for (i, (id, name, on)) in apps.iter().enumerate() {
        let mut r = row(i, 0);
        if let Some(img) = app_icon(st, id) {
            ui.c.image(&img, Rect::new(r.x, r.y + 4.0, 20.0, 20.0), 4.0);
            r.x += 26.0;
            r.w -= 26.0;
        }
        if switch_row(ui, wid_n("notify.app", i as u64), r, name, Some(*on), accent) {
            st.settings.notifications.set(id, !on);
            st.cmd(Command::SaveSettings);
        }
    }

    // What a notice shows at once.
    let n = &st.settings.notifications;
    let (who, text) = (n.who, n.text);
    if switch_row(ui, wid("notify.who"), row(0, 1), "Who it's from", Some(who), accent) {
        st.settings.notifications.who = !who;
        st.cmd(Command::SaveSettings);
    }
    if switch_row(ui, wid("notify.text"), row(1, 1), "Message text", Some(text), accent) {
        st.settings.notifications.text = !text;
        st.cmd(Command::SaveSettings);
    }
    let only = st.settings.notifications.notch_only;
    let r = row(2, 1);
    if switch_row(ui, wid("notify.notch_only"), r, "Only on notch", Some(only), accent) {
        st.settings.notifications.notch_only = !only;
        st.cmd(Command::SaveSettings);
    }
    if ui.hovered(r) {
        super::action_tip(ui, r, "Hide Windows banners for enabled apps. Keep Win+N history.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Dismiss;

    #[test]
    fn opening_one_dismisses_only_that_notification_and_keeps_newer_ids() {
        let mut st = AppState::new(Default::default(), Default::default());
        st.notify_access = NotifyAccess::Allowed;
        for (id, created) in [(4, 12), (7, 9), (8, 6)] {
            st.recent_notifications.push((id, Seen { created, app_id: "Test".into(), app: "Test".into(), lines: vec![] }, None));
        }
        let target = Dismiss::One { id: 7, created: 9 };
        assert!(!st.dismiss_recent(Dismiss::One { id: 7, created: 5 }, |_| panic!("stale click")));
        assert!(st.dismiss_recent(target, |request| request == target));
        assert_eq!(st.recent_notifications.iter().map(|n| n.0).collect::<Vec<_>>(), [4, 8]);
        assert!(!st.dismiss_recent(target, |_| panic!("duplicate click")));
    }

    #[test]
    fn failed_or_denied_dismissal_keeps_history_and_scroll() {
        let mut st = AppState::new(Default::default(), Default::default());
        st.recent_notifications.push((7, Seen { created: 42, app_id: "Test".into(), app: "Test".into(), lines: vec![] }, None));
        st.ui.notification_scroll = 48.0;
        st.notify_access = NotifyAccess::Denied;
        assert!(!st.dismiss_recent(Dismiss::All, |_| panic!("denied")));
        st.notify_access = NotifyAccess::Allowed;
        for target in [Dismiss::All, Dismiss::One { id: 7, created: 42 }] {
            assert!(!st.dismiss_recent(target, |_| false));
            assert_eq!(st.recent_notifications.len(), 1);
            assert_eq!(st.ui.notification_scroll, 48.0);
        }
    }

    #[test]
    fn clearing_windows_history_does_not_hide_future_toasts_in_settings() {
        let mut st = AppState::new(Default::default(), Default::default());
        st.recent_notifications.push((7, Seen { created: 42, app_id: "Test".into(), app: "Test".into(), lines: vec![] }, None));
        st.ui.notification_scroll = 48.0;
        st.notify_access = NotifyAccess::Allowed;
        assert!(st.dismiss_recent(Dismiss::All, |target| target == Dismiss::All));
        assert!(st.recent_notifications.is_empty());
        assert_eq!(st.ui.notification_scroll, 0.0);
        assert!(st.settings.notifications.cleared.is_empty());
    }

    #[test]
    fn bell_is_bounded_and_settings_fit_all_senders() {
        let mut st = AppState::new(Default::default(), Default::default());
        assert_eq!(settings_height(&st), ROWS_Y + MIN_ROWS as f32 * ROW_H);
        for i in 0..10 {
            st.settings.notifications.remember(&format!("App.{i}"), &format!("App {i}"));
            st.recent_notifications.push((i, Seen { created: 0, app_id: i.to_string(), app: "Test".into(), lines: vec![] }, None));
        }
        assert_eq!(settings_height(&st), ROWS_Y + 10.0 * ROW_H);
        assert_eq!(height(&st), 228.0);
    }

    #[test]
    #[ignore = "uses the Windows software renderer"]
    fn scrolling_and_clear_keep_separate_hit_targets() {
        use crate::ui::{Hit, Input, MouseButton};
        use windows::Win32::Foundation::{HWND, RECT};
        for dpi in [96, 120, 144, 192] {
            let mut gfx = crate::gfx::Gfx::new(dpi as f32, HWND::default()).unwrap().software_only();
            let (w, h) = (480 * dpi / 96, 256 * dpi / 96);
            gfx.set_surface(w, h).unwrap();
            let bounds = RECT { left: 0, top: 0, right: w, bottom: h };
            let mut st = AppState::new(Default::default(), Default::default());
            for i in 1..=20 {
                st.recent_notifications.push((i, Seen { created: i.into(), app_id: "Test".into(),
                    app: "Test".into(), lines: vec![format!("Notice {i}")] }, None));
            }
            let mut input = Input::default();
            let mut hits = Vec::<Hit>::new();
            for frame in 0..3 {
                input.still = true;
                if frame == 0 {
                    input.mouse = Some(Point::new(100.0, 110.0));
                    input.wheel = -100.0;
                } else {
                    let target = if frame == 1 { wid_n("recent", 20) } else { wid("noti.clear") };
                    input.mouse = Some(hits.iter().find(|h| h.id == target).unwrap().rect.center());
                    input.clicked = Some((target, MouseButton::Left));
                }
                hits.clear();
                let mut canvas = gfx.begin(bounds).unwrap();
                let mut ui = Ui::new(&mut canvas, &mut input, &mut hits, frame as f64);
                draw(&mut ui, &mut st, Rect::new(8.0, 8.0, 464.0, 228.0));
                gfx.end().unwrap();
                assert_eq!(st.ui.notification_scroll, 768.0);
                assert!(hits.iter().filter(|h| h.id != wid("noti.clear")).all(|h| h.rect.y >= 44.0 && h.rect.bottom() <= 236.0));
                if frame == 1 { assert_eq!(st.cmds, [Command::Notify(NotifyCmd::Open(20))]); }
                if frame == 2 { assert_eq!(st.cmds, [Command::Notify(NotifyCmd::Clear)]); }
                st.cmds.clear();
                input.end_frame();
            }
        }
    }

    #[test]
    fn allow_shows_only_while_windows_can_be_asked() {
        let asks = |a| access_look(a).1.into_iter().map(|b| b.1).collect::<Vec<_>>();
        assert_eq!(asks(NotifyAccess::Ask), [NotifyCmd::Ask]);
        assert_eq!(asks(NotifyAccess::Unanswered), [NotifyCmd::Ask, NotifyCmd::OpenWindowsSettings]);
        assert_eq!(asks(NotifyAccess::Denied), [NotifyCmd::OpenWindowsSettings]);
        for a in [NotifyAccess::Unknown, NotifyAccess::NoPackage, NotifyAccess::Asking, NotifyAccess::Allowed, NotifyAccess::Failed] {
            assert!(asks(a).is_empty(), "{a:?}");
        }
    }
}
