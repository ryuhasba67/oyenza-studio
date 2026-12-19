//! Discord: who is in the voice rooms of the server your bot sits in.

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::services::discord::{self, Link};
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use poni_core::geom::{palette, Rect};

const ROOM_H: f32 = 40.0;
const MAX_ROOMS: usize = 4;
const SETUP_H: f32 = 176.0;
const INPUT_H: f32 = 34.0;
const FOOT_H: f32 = 30.0;

pub fn height(st: &AppState) -> f32 {
    let ask_id = if st.settings.discord_user.is_empty() { INPUT_H + 8.0 } else { 0.0 };
    match st.discord.link {
        Link::Online => st.discord.rooms.len().clamp(1, MAX_ROOMS) as f32 * ROOM_H + FOOT_H + 8.0 + ask_id,
        _ if discord::token_saved() => 64.0 + FOOT_H,
        _ => SETUP_H,
    }
}

pub fn next_wake(_st: &AppState) -> Option<f64> {
    None
}

pub fn draw(ui: &mut Ui, st: &mut AppState, area: Rect) {
    let dim = TextStyle::footnote().color(palette::TEXT_DIM);
    let accent = st.accent;
    if !discord::token_saved() {
        // ---- Setup: paste the bot's token.
        ui.c.text(
            "1  discord.com/developers › New Application › Bot › Reset Token, copy it.\n2  OAuth2 › URL Generator: tick bot and View Channels, open the link, add it to your server.\n3  Paste the token here. No special intents are needed; the bot only sees voice rooms.",
            Rect::new(area.x, area.y, area.w, 100.0),
            &dim.clone().line_spacing(1.2),
        );
        let input = Rect::new(area.x, area.y + 108.0, area.w, INPUT_H);
        let r = ui.text_input_row(wid("discord.token"), input, &mut st.ui.discord_input, "Bot token, Enter to save", 120, accent, Some(Icon::Headphones));
        if r.submitted && !st.ui.discord_input.trim().is_empty() {
            discord::save_token(&st.ui.discord_input);
            st.ui.discord_input.clear();
        }
        return;
    }
    match &st.discord.link {
        Link::Online => {
            if st.discord.rooms.is_empty() {
                ui.c.text("Nobody in a voice room", Rect::new(area.x + 2.0, area.y, area.w, ROOM_H), &dim);
            }
            let mut y = area.y;
            for (i, room) in st.discord.rooms.iter().take(MAX_ROOMS).enumerate() {
                let r = Rect::new(area.x, y, area.w, ROOM_H - 4.0);
                ui.c.fill_rrect(r, 10.0, palette::SURFACE_HOVER);
                ui.c.icon(Icon::Headphones, Rect::new(r.x + 10.0, r.center().y - 8.0, 16.0, 16.0), accent);
                let head = if room.mine { format!("You're in {} · {}", room.name, room.members.len()) } else { format!("{} · {}", room.name, room.members.len()) };
                ui.c.text(&head, Rect::new(r.x + 34.0, r.y + 2.0, r.w - 44.0, 18.0), &TextStyle::footnote().weight(Weight::Semibold));
                ui.c.text(&room.members.join(", "), Rect::new(r.x + 34.0, r.y + 19.0, r.w - 44.0, 16.0), &TextStyle::caption().color(palette::TEXT_DIM));
                let _ = wid_n("discord.room", i as u64);
                y += ROOM_H;
            }
        }
        Link::Failed(why) => {
            ui.c.text(&format!("Can't reach Discord: {why}"), Rect::new(area.x, area.y, area.w, 40.0), &dim);
        }
        _ => ui.c.text("Connecting to Discord…", Rect::new(area.x, area.y, area.w, 40.0), &dim),
    }
    if matches!(st.discord.link, Link::Online) && st.settings.discord_user.is_empty() {
        let y = area.y + height(st) - FOOT_H - INPUT_H - 8.0;
        let r = ui.text_input_row(wid("discord.user"), Rect::new(area.x, y, area.w - 120.0, INPUT_H), &mut st.ui.discord_user_input, "Your user ID (Developer Mode › Copy User ID), Enter", 24, accent, None);
        if r.submitted && !st.ui.discord_user_input.trim().is_empty() {
            st.settings.discord_user = st.ui.discord_user_input.trim().to_owned();
            discord::set_user(&st.settings.discord_user);
            st.cmd(crate::commands::Command::SaveSettings);
            st.ui.discord_user_input.clear();
        }
    }
    let foot = Rect::new(area.right() - 110.0, area.y + height(st) - FOOT_H - 8.0 + 4.0, 110.0, 26.0);
    if ui.pill(wid("discord.forget"), foot, "Forget bot", None, PillStyle::Utility).clicked {
        discord::forget_token();
    }
}
