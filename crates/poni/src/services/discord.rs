//! Discord voice rooms, through a bot of your own that sits in your server:
//! who is in each room, and who just came in. Read-only. The bot listens on
//! Discord's Gateway for guilds and voice states only: no messages, no
//! message content. Its token is sealed with DPAPI (`services::secret`).

use crate::events::{AppEvent, EventSink};
use crate::services::{secret, ws};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// GUILDS (1 << 0) and GUILD_VOICE_STATES (1 << 7). Nothing privileged.
const INTENTS: u64 = (1 << 0) | (1 << 7);
/// Raised by the page when the token was saved or forgotten.
static RESTART: AtomicBool = AtomicBool::new(false);
/// Your own user id, if you gave it: the room you are in comes first, and
/// joins elsewhere stay quiet while you are in a room.
static USER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

pub fn set_user(id: &str) {
    if let Ok(mut user) = USER.lock() {
        let id = id.trim().to_owned();
        if *user != id {
            *user = id;
            RESTART.store(true, Ordering::SeqCst);
        }
    }
}

fn my_id() -> String {
    USER.lock().map(|u| u.clone()).unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Link {
    #[default]
    NoToken,
    Connecting,
    Online,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub name: String,
    pub members: Vec<String>,
    /// The room you are in.
    pub mine: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscordView {
    pub link: Link,
    pub rooms: Vec<Room>,
}

#[derive(Clone, Debug)]
pub enum DiscordEvent {
    View(DiscordView),
    Joined { who: String, room: String },
}

pub fn token_saved() -> bool {
    secret::load(&crate::paths::discord_token_path()).is_some()
}

pub fn save_token(token: &str) {
    let _ = secret::save(&crate::paths::discord_token_path(), token.trim());
    RESTART.store(true, Ordering::SeqCst);
}

pub fn forget_token() {
    let _ = secret::delete(&crate::paths::discord_token_path());
    RESTART.store(true, Ordering::SeqCst);
}

pub fn start(sink: EventSink) {
    let _ = std::thread::Builder::new().name("poni-discord".into()).spawn(move || {
        let mut backoff = 5u64;
        loop {
            RESTART.store(false, Ordering::SeqCst);
            let Some(token) = secret::load(&crate::paths::discord_token_path()).filter(|t| !t.trim().is_empty()) else {
                sink.send(AppEvent::Discord(DiscordEvent::View(DiscordView::default())));
                while !RESTART.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_secs(2));
                }
                continue;
            };
            send_view(&sink, Link::Connecting, Vec::new());
            let why = match session(&sink, token.trim()) {
                Ok(()) => {
                    backoff = 5;
                    "the connection ended".to_owned()
                }
                Err(e) => e,
            };
            if RESTART.load(Ordering::SeqCst) {
                continue;
            }
            crate::pwarn!("discord: {why}");
            send_view(&sink, Link::Failed(why), Vec::new());
            std::thread::sleep(Duration::from_secs(backoff));
            backoff = (backoff * 2).min(120);
        }
    });
}

fn send_view(sink: &EventSink, link: Link, rooms: Vec<Room>) {
    sink.send(AppEvent::Discord(DiscordEvent::View(DiscordView { link, rooms })));
}

/// What the bot has seen of the guilds it is in.
#[derive(Default)]
struct World {
    /// Voice and stage channel id -> name.
    rooms: HashMap<String, String>,
    /// User id -> name to show.
    names: HashMap<String, String>,
    /// User id -> the room they are in now.
    inside: HashMap<String, String>,
    me: String,
}

impl World {
    fn learn_member(&mut self, m: &Value) {
        let Some(user) = m.get("user") else { return };
        let Some(id) = user.get("id").and_then(Value::as_str) else { return };
        let name = ["nick"]
            .iter()
            .find_map(|k| m.get(*k).and_then(Value::as_str))
            .or_else(|| user.get("global_name").and_then(Value::as_str))
            .or_else(|| user.get("username").and_then(Value::as_str))
            .unwrap_or("Someone");
        self.names.insert(id.to_owned(), name.to_owned());
    }

    fn learn_channel(&mut self, c: &Value) {
        let kind = c.get("type").and_then(Value::as_i64).unwrap_or(-1);
        if kind != 2 && kind != 13 {
            return;
        }
        if let (Some(id), Some(name)) = (c.get("id").and_then(Value::as_str), c.get("name").and_then(Value::as_str)) {
            self.rooms.insert(id.to_owned(), name.to_owned());
        }
    }

    fn my_room(&self) -> Option<&String> {
        let me = my_id();
        if me.is_empty() {
            None
        } else {
            self.inside.get(&me)
        }
    }

    fn view(&self) -> Vec<Room> {
        let mine = self.my_room();
        let mut out: Vec<Room> = Vec::new();
        for (id, name) in &self.rooms {
            let mut members: Vec<String> = self
                .inside
                .iter()
                .filter(|(_, room)| *room == id)
                .map(|(user, _)| self.names.get(user).cloned().unwrap_or_else(|| "Someone".into()))
                .collect();
            if !members.is_empty() {
                members.sort();
                out.push(Room { name: name.clone(), members, mine: mine == Some(id) });
            }
        }
        out.sort_by(|a, b| b.mine.cmp(&a.mine).then_with(|| a.name.cmp(&b.name)));
        out
    }
}

fn session(sink: &EventSink, token: &str) -> Result<(), String> {
    let socket = ws::Socket::connect("gateway.discord.gg", 443, true, "/?v=10&encoding=json", "x", "OyenzaStudio-fork")?;
    let seq = Arc::new(AtomicI64::new(-1));
    let alive = Arc::new(AtomicBool::new(true));
    let mut world = World::default();
    let mut ready = false;
    let result = loop {
        let text = match socket.receive() {
            Ok(Some(t)) => t,
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        };
        let Ok(msg) = serde_json::from_str::<Value>(&text) else { continue };
        if let Some(s) = msg.get("s").and_then(Value::as_i64) {
            seq.store(s, Ordering::SeqCst);
        }
        match msg.get("op").and_then(Value::as_i64) {
            Some(10) => {
                let every = msg["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250);
                heartbeat(socket.clone(), seq.clone(), alive.clone(), every);
                let hello = json!({"op": 2, "d": {
                    "token": token, "intents": INTENTS,
                    "properties": {"os": "windows", "browser": "oyenza-studio-fork", "device": "oyenza-studio-fork"}
                }});
                socket.text(&hello.to_string())?;
            }
            Some(7) => break Ok(()),
            Some(9) => break Err("Discord asked to start over".into()),
            Some(0) => {
                let d = &msg["d"];
                match msg.get("t").and_then(Value::as_str) {
                    Some("READY") => {
                        world.me = d["user"]["id"].as_str().unwrap_or_default().to_owned();
                        send_view(sink, Link::Online, Vec::new());
                    }
                    Some("GUILD_CREATE") => {
                        for c in d["channels"].as_array().into_iter().flatten() {
                            world.learn_channel(c);
                        }
                        for m in d["members"].as_array().into_iter().flatten() {
                            world.learn_member(m);
                        }
                        for v in d["voice_states"].as_array().into_iter().flatten() {
                            if let Some(m) = v.get("member") {
                                world.learn_member(m);
                            }
                            if let (Some(u), Some(c)) = (v["user_id"].as_str(), v["channel_id"].as_str()) {
                                world.inside.insert(u.to_owned(), c.to_owned());
                            }
                        }
                        send_view(sink, Link::Online, world.view());
                    }
                    Some("CHANNEL_CREATE") | Some("CHANNEL_UPDATE") => {
                        world.learn_channel(d);
                        send_view(sink, Link::Online, world.view());
                    }
                    Some("VOICE_STATE_UPDATE") => {
                        if let Some(m) = d.get("member") {
                            world.learn_member(m);
                        }
                        let Some(user) = d["user_id"].as_str() else { continue };
                        let before = world.inside.get(user).cloned();
                        match d["channel_id"].as_str() {
                            Some(room) => {
                                world.inside.insert(user.to_owned(), room.to_owned());
                                let elsewhere = world.my_room().is_some_and(|mine| mine != room);
                                if before.as_deref() != Some(room) && user != world.me && ready && !elsewhere {
                                    let who = world.names.get(user).cloned().unwrap_or_else(|| "Someone".into());
                                    let room = world.rooms.get(room).cloned().unwrap_or_else(|| "a voice room".into());
                                    sink.send(AppEvent::Discord(DiscordEvent::Joined { who, room }));
                                }
                            }
                            None => {
                                world.inside.remove(user);
                            }
                        }
                        send_view(sink, Link::Online, world.view());
                    }
                    _ => {}
                }
                // The guild snapshots come right after READY; joins after
                // that are news.
                if msg.get("t").and_then(Value::as_str) == Some("GUILD_CREATE") {
                    ready = true;
                }
            }
            _ => {}
        }
    };
    alive.store(false, Ordering::SeqCst);
    socket.close();
    result
}

/// Beats on its own thread until the session ends, and ends the session
/// when the token was changed.
fn heartbeat(socket: ws::Socket, seq: Arc<AtomicI64>, alive: Arc<AtomicBool>, every_ms: u64) {
    let _ = std::thread::Builder::new().name("poni-discord-beat".into()).spawn(move || {
        let tick = Duration::from_millis(500);
        let mut waited = 0u64;
        while alive.load(Ordering::SeqCst) {
            std::thread::sleep(tick);
            waited += 500;
            if RESTART.load(Ordering::SeqCst) {
                socket.close();
                return;
            }
            if waited >= every_ms {
                waited = 0;
                let s = seq.load(Ordering::SeqCst);
                let d = if s < 0 { Value::Null } else { json!(s) };
                if socket.text(&json!({"op": 1, "d": d}).to_string()).is_err() {
                    return;
                }
            }
        }
    });
}
