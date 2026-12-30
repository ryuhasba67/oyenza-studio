//! One short-lived worker per check, download or confirmed installation.
use crate::events::{AppEvent, EventSink};
use crate::services::http::{Client, MtaGuard};
use poni_core::update::{self, Release};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub enum UpdateEvent {
    Checked(Result<Option<Release>, String>),
    Downloaded(Result<PathBuf, String>),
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

fn path(rel: &Release) -> Result<PathBuf, String> {
    // The MSIX process can read a virtual LocalAppData path, but Setup
    // needs a physical path when it reopens its own embedded payload.
    let cache = if rel.portable() || std::env::var_os("PONI_HOME").is_some() {
        crate::paths::cache_dir()
    } else {
        let folder = windows::Storage::ApplicationData::Current()
            .and_then(|data| data.LocalCacheFolder())
            .and_then(|dir| dir.Path())
            .map_err(|e| format!("MSIX update cache unavailable: {e}"))?;
        let root = PathBuf::from(folder.to_os_string());
        if !root.is_absolute() {
            return Err("invalid MSIX cache path".into());
        }
        root.join("Local").join("Poni")
    };
    Ok(cache.join("fork-updates").join(&rel.name))
}

// Keep a read-only handle through process creation so the verified package
// cannot be overwritten or removed between hashing and launch.
fn verified(file: &Path, rel: &Release) -> std::io::Result<std::fs::File> {
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
    let mut handle = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(file)?;
    let meta = handle.metadata()?;
    if !meta.is_file() || meta.len() != rel.size {
        return Err(std::io::Error::other("package size mismatch"));
    }
    let mut bytes = Vec::with_capacity(rel.size as usize);
    handle.read_to_end(&mut bytes)?;
    if !rel.matches(&bytes) {
        return Err(std::io::Error::other("package SHA-256 mismatch"));
    }
    Ok(handle)
}

pub fn download(rel: &Release) -> Result<PathBuf, String> {
    let file = path(rel)?;
    if verified(&file, rel).is_ok() {
        return Ok(file);
    }
    let bytes = get(&rel.url(), 180, rel.size)?;
    if !rel.matches(&bytes) {
        return Err("package size or SHA-256 mismatch".into());
    }
    poni_core::store::write_bytes_atomic(&file, &bytes).map_err(|e| e.to_string())?;
    Ok(file)
}

pub fn install(rel: &Release) -> Result<(), String> {
    if rel.portable() == crate::autostart::packaged() {
        return Err("wrong update package".into());
    }
    let file = path(rel)?;
    if rel.portable() {
        verified(&file, rel).map_err(|e| e.to_string())?;
        return portable(rel, &file).map_err(|e| e.to_string());
    }
    let mut child = launch_setup(&file, rel).map_err(|e| format!("cannot start Setup: {e}"))?;
    let status = child.wait().map_err(|e| e.to_string())?;
    // Closing the NSIS wizard returns 1, Inno Setup returns 2. Neither
    // means the update was installed. Leave the offer ready for another try.
    if status.success() || matches!(status.code(), Some(1 | 2)) {
        crate::pinfo!("updates: Setup {} closed with {status}", rel.version);
        Ok(())
    } else {
        Err(format!("Setup exited with {status}"))
    }
}

fn launch_setup(file: &Path, rel: &Release) -> std::io::Result<std::process::Child> {
    let _verified = verified(file, rel)?;
    Command::new(file).spawn()
}

fn portable(rel: &Release, file: &Path) -> std::io::Result<()> {
    let ps = crate::shell::system_powershell().ok_or_else(|| std::io::Error::other("PowerShell unavailable"))?;
    let mut child = Command::new(ps)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../../../../tools/update-portable.ps1"),
        ])
        .env("PONI_ZIP", file)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_setup_cannot_change_during_launch() {
        let dir = std::env::temp_dir().join(format!("oyenza-setup-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("Cài đặt.exe");
        let rel = Release {
            version: "0.2.36".into(), name: "Oyenza-Studio-0.2.36-Setup.exe".into(),
            headline: String::new(), size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        assert!(verified(&file, &rel).is_err());
        std::fs::write(&file, b"abc").unwrap();
        let locked = verified(&file, &rel).unwrap();
        assert!(std::fs::write(&file, b"xyz").is_err());
        assert!(std::fs::remove_file(&file).is_err());
        drop(locked);
        std::fs::write(&file, b"xyz").unwrap();
        assert!(verified(&file, &rel).is_err());
        std::fs::write(&file, b"abcd").unwrap();
        assert!(verified(&file, &rel).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "opens the pinned 0.2.36 Setup on a Windows desktop and cancels at the welcome page"]
    fn setup_opens_from_physical_cache_and_cancels() {
        use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
        unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> BOOL {
            let (pid, found) = unsafe { &mut *(data.0 as *mut (u32, HWND)) };
            let mut owner = 0;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)); }
            if owner == *pid {
                let mut title = [0u16; 128];
                let n = unsafe { GetWindowTextW(hwnd, &mut title) };
                if String::from_utf16_lossy(&title[..n as usize]).contains("Oyenza Studio 0.2.36") {
                    *found = hwnd;
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
        let rel = Release {
            version: "0.2.36".into(), name: "Oyenza-Studio-0.2.36-Setup.exe".into(),
            headline: String::new(), size: 3819595,
            sha256: "d42ea599f9f212108e8454bc7d010739313a973f1057826349be41a2655570d8".into(),
        };
        let dir = std::env::var_os("PONI_TEST_SETUP_DIR").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../builds/0.2.36"));
        let mut child = launch_setup(&dir.join(&rel.name), &rel).unwrap();
        let mut search = (child.id(), HWND::default());
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            if let Some(status) = child.try_wait().unwrap() {
                assert!(!search.1.is_invalid());
                assert_eq!(status.code(), Some(1));
                return;
            }
            if search.1.is_invalid() {
                let _ = unsafe { EnumWindows(Some(find), LPARAM(&mut search as *mut _ as isize)) };
                if !search.1.is_invalid() {
                    let _ = unsafe { PostMessageW(search.1, WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("Setup did not open and cancel");
    }
}
