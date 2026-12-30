//! One short-lived worker per check, download or confirmed installation.
use crate::events::{AppEvent, EventSink};
use crate::services::http::{Client, MtaGuard};
use poni_core::update::{self, Release};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

pub enum UpdateEvent {
    Checked(Result<Option<Release>, String>),
    Downloaded(Result<(), String>),
    Installing(Result<(), String>),
}

pub fn run(sink: EventSink, job: impl FnOnce() -> UpdateEvent + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new().name("poni-update".into()).spawn(move || {
        let _com = MtaGuard::new();
        sink.send(AppEvent::Update(job()));
    })?;
    Ok(())
}

fn get(url: &str, seconds: u64, limit: u64) -> Result<Vec<u8>, String> {
    let client = Client::uncached("Oyenza-Studio").map_err(|e| e.to_string())?;
    let (code, bytes) = client
        .get_bytes(url, Duration::from_secs(seconds), limit, |_| {})
        .map_err(|e| e.to_string())?;
    if code != 200 {
        return Err(format!("GitHub HTTP {code}"));
    }
    Ok(bytes)
}

pub fn check(portable: bool) -> Result<Option<Release>, String> {
    let body = get(update::API, 20, 512 * 1024)?;
    update::candidate(&body, crate::version::VERSION, portable).map_err(str::to_owned)
}

fn path(rel: &Release) -> std::path::PathBuf {
    crate::paths::cache_dir().join("fork-updates").join(&rel.name)
}

fn verified(rel: &Release) -> bool {
    let file = path(rel);
    file.metadata().is_ok_and(|m| m.is_file() && m.len() == rel.size) && std::fs::read(file).is_ok_and(|b| rel.matches(&b))
}

pub fn download(rel: &Release) -> Result<(), String> {
    if verified(rel) {
        return Ok(());
    }
    let bytes = get(&rel.url(), 180, rel.size)?;
    if !rel.matches(&bytes) {
        return Err("package size or SHA-256 mismatch".into());
    }
    poni_core::store::write_bytes_atomic(&path(rel), &bytes).map_err(|e| e.to_string())
}

pub fn install(rel: &Release) -> Result<(), String> {
    if rel.portable() == crate::autostart::packaged() || !verified(rel) {
        return Err("wrong package or downloaded file changed".into());
    }
    if !rel.portable() {
        // The signed MSIX installer handles consent, certificate trust and relaunch.
        let status = Command::new(path(rel)).status().map_err(|e| e.to_string())?;
        // Inno exits with 2 when the user cancels during the wizard.
        return if status.success() || status.code() == Some(2) {
            Ok(())
        } else {
            Err(format!("Setup exited with {status}"))
        };
    }
    portable(rel).map_err(|e| e.to_string())
}

fn portable(rel: &Release) -> std::io::Result<()> {
    let ps = crate::shell::system_powershell().ok_or_else(|| std::io::Error::other("PowerShell unavailable"))?;
    let mut child = Command::new(ps)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../../../../tools/update-portable.ps1"),
        ])
        .env("PONI_ZIP", path(rel))
        .env("PONI_EXE", std::env::current_exe()?)
        .env("PONI_SHA256", &rel.sha256)
        .env("PONI_VERSION", &rel.version)
        .env("PONI_PID", std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // Stay open if the folder is read-only or the archive is incomplete.
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
    if line.trim() != "READY" {
        let _ = child.wait();
        return Err(std::io::Error::other("could not stage the portable update"));
    }
    child.stdin.take().unwrap().write_all(b"install\n")
}
