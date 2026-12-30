//! The existing minute timer schedules checks. Only the announced version is
//! persisted, so local files can never supply a download URL or expected hash.
use crate::events::{AppEvent, EventSink};
use crate::icons::Icon;
use crate::services::update::{self, UpdateEvent};
use crate::state::{AppState, InlineAction, Notice, NoticeAction, Said, UpdateView};
use crate::version::VERSION;
use poni_core::geom::{palette, Color};
use poni_core::store::{load_json, write_json_atomic};
use poni_core::update::{Release, CHECK_EVERY_S};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Available,
    Downloading,
    Ready,
    Installing,
    Setup,
    Failed,
}

impl Phase {
    pub fn action(self) -> (&'static str, &'static str) {
        match self {
            Self::Available => ("Download", "Download and verify the package from GitHub"),
            Self::Downloading => ("Downloading…", "Checking package size and SHA-256"),
            Self::Ready => ("Install now", "Save and close Oyenza Studio to apply the update"),
            Self::Installing => ("Preparing…", "Checking the downloaded files"),
            Self::Setup => ("Installing…", "Follow the Setup window or close it to cancel"),
            Self::Failed => ("Retry", "Update failed. Try again or open the release notes."),
        }
    }
}

fn history() -> std::path::PathBuf {
    crate::paths::cache_dir().join("fork-update-notice.json")
}

impl UpdateView {
    pub fn start(&mut self, now: f64) {
        self.looks = true;
        self.announced = load_json::<String>(&history()).0;
        self.due = now + 60.0;
    }

    fn remember(&mut self) {
        let Some(rel) = &self.offer else { return };
        if self.announced == rel.version {
            return;
        }
        self.announced.clone_from(&rel.version);
        if let Err(e) = write_json_atomic(&history(), &self.announced) {
            crate::pwarn!("updates: could not remember announcement ({e})");
        }
    }

    pub fn check(&mut self, sink: &EventSink, tray: bool) {
        if !self.looks || matches!(self.phase, Phase::Downloading | Phase::Installing | Phase::Setup) {
            return;
        }
        self.tray_check |= tray;
        if self.checking {
            return;
        }
        let portable = !crate::autostart::packaged();
        self.checking = true;
        if let Err(e) = update::run(sink.clone(), move || UpdateEvent::Checked(update::check(portable))) {
            sink.send(AppEvent::Update(UpdateEvent::Checked(Err(e.to_string()))));
        }
    }

    pub fn apply(&mut self, sink: &EventSink) {
        if !self.looks || self.checking {
            return;
        }
        let Some(rel) = self.offer.clone() else { return };
        let install = match self.phase {
            Phase::Downloading | Phase::Installing | Phase::Setup => return,
            Phase::Ready => true,
            _ => false,
        };
        self.phase = if !install { Phase::Downloading } else if rel.portable() { Phase::Installing } else { Phase::Setup };
        if let Err(e) = update::run(sink.clone(), move || {
            if install {
                UpdateEvent::Installing(update::install(&rel))
            } else {
                UpdateEvent::Downloaded(update::download(&rel))
            }
        }) {
            sink.send(AppEvent::Update(UpdateEvent::Downloaded(Err(e.to_string()))));
        }
    }
}

/// Only a prepared Portable installer needs the parent to leave now. Setup
/// has its own confirmation and may be cancelled without closing the app.
pub fn receive(st: &mut AppState, sink: &EventSink, event: UpdateEvent, awake: bool) -> bool {
    let u = &mut st.update;
    match event {
        UpdateEvent::Checked(result) => {
            u.checking = false;
            u.due = st.now + CHECK_EVERY_S;
            let tray = std::mem::take(&mut u.tray_check);
            let failed = result.is_err();
            match result {
                Ok(offer) => {
                    if u.offer != offer {
                        u.phase = Phase::Available;
                        u.setup_path = None;
                        u.offer = offer;
                        u.sheet &= u.offer.is_some();
                        if st.notice.as_ref().is_some_and(is_new_version_notice) {
                            st.notice = None;
                        }
                    }
                    if u.offer.is_some() && awake && st.settings.check_updates && st.settings.download_updates && u.phase != Phase::Ready {
                        u.apply(sink);
                    }
                }
                Err(e) => crate::pwarn!("updates: {e}"),
            }
            if u.said == Some(Said::Checking) {
                if !failed {
                    u.remember();
                }
                u.said = if failed {
                    Some(Said::Failed)
                } else if u.offer.is_none() {
                    Some(Said::UpToDate)
                } else {
                    None
                };
            }
            if tray {
                if failed {
                    st.notify(
                        Icon::Unlink,
                        palette::ORANGE,
                        "Couldn't check for updates",
                        "Try again later",
                        6.0,
                        None,
                    );
                } else if let Some(rel) = &u.offer {
                    st.notice = Some(new_version_notice(rel, st.accent, st.now + 12.0));
                    u.remember();
                } else {
                    st.notify(Icon::CheckCircle, palette::GREEN, "Oyenza Studio is up to date", VERSION, 6.0, None);
                }
            }
        }
        UpdateEvent::Downloaded(Ok(path)) => {
            u.setup_path = u.offer.as_ref().filter(|rel| !rel.portable()).and_then(|_| path.to_str().map(str::to_owned));
            u.phase = Phase::Ready;
        }
        UpdateEvent::Installing(Ok(())) => {
            u.phase = Phase::Ready;
            return u.offer.as_ref().is_some_and(Release::portable);
        }
        UpdateEvent::Downloaded(Err(e)) | UpdateEvent::Installing(Err(e)) => {
            crate::pwarn!("updates: {e}");
            u.setup_path = None;
            u.phase = Phase::Failed;
        }
    }
    false
}

pub fn announce(st: &mut AppState) {
    let Some(rel) = &st.update.offer else { return };
    if !st.settings.check_updates || st.update.announced == rel.version {
        return;
    }
    st.notice = Some(new_version_notice(rel, st.accent, st.now + 15.0));
    st.update.remember();
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateLine {
    None,
    Check,
    Offer(String),
}

pub fn menu_line(st: &AppState) -> UpdateLine {
    match &st.update.offer {
        Some(r) => UpdateLine::Offer(r.version.clone()),
        None if st.update.looks => UpdateLine::Check,
        None => UpdateLine::None,
    }
}

/// "Update available 0.2.5" (the version dimmer) over the release's
/// headline, and Hide. Clicked, it opens the Update sheet.
pub fn new_version_notice(rel: &Release, accent: Color, until: f64) -> Notice {
    Notice {
        icon: Icon::Download,
        color: accent,
        title: "Update available".into(),
        title_dim: rel.version.clone(),
        subtitle: rel.headline.clone(),
        until,
        action: Some(NoticeAction::OpenUpdate),
        inline: Some(InlineAction::Hide),
        reveal: None,
    }
}

fn is_new_version_notice(n: &Notice) -> bool {
    n.action == Some(NoticeAction::OpenUpdate)
}

/// "Updated to 0.2.5" once, with What's new.
pub fn updated_notice(headline: Option<String>, until: f64) -> Notice {
    Notice {
        icon: Icon::CheckCircle,
        color: palette::GREEN,
        title: format!("Updated to {VERSION}"),
        title_dim: String::new(),
        subtitle: headline.unwrap_or_else(|| "See what's new in this version".into()),
        until,
        action: None,
        inline: Some(InlineAction::WhatsNew),
        reveal: None,
    }
}
