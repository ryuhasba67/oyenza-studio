//! UserNotification has no launch arguments. Resolve completed SuDM jobs
//! locally. For other senders invoke a real AppsFolder item, never Win+N.
use super::{AppEvent, EventSink, NotifyEvent, Seen};
use crate::shell;
use serde::Deserialize;
use std::path::{Component, Path, PathBuf, Prefix};
use windows::core::w;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
};

const SUDM: &str = "SuDM.SuDownloadManager";

pub fn open(seen: Seen, sink: EventSink) {
    shell::run("notification", move || {
        let opened = if seen.app_id.eq_ignore_ascii_case(SUDM) {
            download(&seen).is_some_and(|file| shell::reveal_now(&file.to_string_lossy()))
                || restore_sudm()
        } else {
            shell::open_sender(&seen.app_id)
        };
        if !opened {
            sink.send(AppEvent::Notify(NotifyEvent::OpenFailed));
        }
    });
}

// Same restore target used by SuDM when a second instance starts.
fn restore_sudm() -> bool {
    unsafe {
        let Ok(hwnd) = FindWindowW(None, w!("Su Download Manager")) else { return false };
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !crate::services::sysmon::exe_path(pid).is_some_and(|p|
            Path::new(&p).file_name().is_some_and(|n| n.eq_ignore_ascii_case("SuDM.exe"))) {
            return false;
        }
        let shown = ShowWindowAsync(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd).as_bool() || shown.as_bool()
    }
}

// Ignore everything except file location, completion status and timestamp.
// Never log the queue, copy it to app settings or execute a downloaded file.
#[derive(Deserialize)]
struct Queue { jobs: Vec<Job> }
#[derive(Deserialize)]
struct Job { status: String, name: String, folder: PathBuf, completed_at: Option<Completion> }
#[derive(Deserialize)]
struct Completion { date: String, time: String }

fn download(seen: &Seen) -> Option<PathBuf> {
    use std::io::Read;
    if !seen.app_id.eq_ignore_ascii_case(SUDM) { return None; }
    let [title, name] = seen.lines.as_slice() else { return None };
    if title != "Tải xuống hoàn tất" && !title.starts_with("Hoàn tất · ") { return None; }
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"SuDM\queue.json");
    let file = std::fs::File::open(path).ok()?;
    const LIMIT: u64 = 32 * 1024 * 1024;
    if file.metadata().ok()?.len() > LIMIT { return None; }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT { return None; }
    let file = resolve(serde_json::from_slice(&bytes).ok()?, name, local_seconds(seen.created)?)?;
    file.is_file().then_some(file)
}

fn seconds(t: SYSTEMTIME) -> Option<u64> {
    let mut stamp = FILETIME::default();
    unsafe { SystemTimeToFileTime(&t, &mut stamp) }.ok()?;
    Some(((u64::from(stamp.dwHighDateTime) << 32) | u64::from(stamp.dwLowDateTime)) / 10_000_000)
}

// SuDM records wall time to the second. Compare in the same local calendar,
// including the case where delivery straddles midnight.
fn local_seconds(created: i64) -> Option<u64> {
    if created <= 0 { return None; }
    let stamp = FILETIME { dwLowDateTime: created as u32, dwHighDateTime: (created >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&stamp, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
    }
    seconds(local)
}

impl Completion {
    fn seconds(&self) -> Option<u64> {
        let triple = |text: &str, delimiter| -> Option<[u16; 3]> {
            let mut parts = text.split(delimiter);
            let values = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
            parts.next().is_none().then_some(values)
        };
        let [day, month, year] = triple(&self.date, '/')?;
        let [hour, minute, second] = triple(&self.time, ':')?;
        seconds(SYSTEMTIME {
            wYear: year, wMonth: month, wDay: day, wHour: hour, wMinute: minute, wSecond: second,
            ..Default::default()
        })
    }
}

fn resolve(queue: Queue, name: &str, created: u64) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\', ':']) || name == "." || name == ".." { return None; }
    let mut best = None;
    let mut ambiguous = false;
    for job in queue.jobs {
        if job.status != "done" || job.name != name { continue; }
        let Some(time) = job.completed_at.and_then(|c| c.seconds()) else { continue };
        let Some(delay @ 0..=60) = created.checked_sub(time) else { continue };
        let mut parts = job.folder.components();
        if !matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
            || !job.folder.is_absolute() || parts.any(|p| p == Component::ParentDir) { continue; }
        let file = job.folder.join(job.name);
        match &best {
            Some((d, path)) if *d == delay => ambiguous |= *path != file,
            Some((d, _)) if *d < delay => {}
            _ => { best = Some((delay, file)); ambiguous = false; }
        }
    }
    best.filter(|_| !ambiguous).map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(dir: &str, time: &str) -> Job {
        Job { status: "done".into(), name: "demo.zip".into(), folder: dir.into(),
            completed_at: Some(Completion { date: "01/01/2027".into(), time: time.into() }) }
    }

    #[test]
    fn downloads_with_identical_titles_use_the_clicked_completion() {
        let now = Completion { date: "02/01/2027".into(), time: "00:00:01".into() }.seconds().unwrap();
        let jobs = vec![job(r"D:\Old", "23:59:10"), job(r"D:\New", "23:59:59")];
        assert_eq!(resolve(Queue { jobs }, "demo.zip", now), Some(PathBuf::from(r"D:\New\demo.zip")));
        let jobs = vec![job(r"D:\One", "23:59:59"), job(r"D:\Two", "23:59:59")];
        assert_eq!(resolve(Queue { jobs }, "demo.zip", now), None);
    }

    #[test]
    fn no_guessing_from_toast_text_or_stale_jobs() {
        let time = "12:00:00";
        let mut item = job(r"D:\Downloads", time);
        let now = item.completed_at.as_ref().unwrap().seconds().unwrap();
        item.status = "running".into();
        assert!(resolve(Queue { jobs: vec![item] }, "demo.zip", now).is_none());
        for dir in [r"..\Other", r"\\server\share", r"C:\data\..\other"] {
            assert!(resolve(Queue { jobs: vec![job(dir, time)] }, "demo.zip", now).is_none());
        }
        for name in [r"..\demo.zip", "demo.zip:stream", "different.zip"] {
            assert!(resolve(Queue { jobs: vec![job(r"D:\Downloads", time)] }, name, now).is_none());
        }
        assert!(resolve(Queue { jobs: vec![job(r"D:\Downloads", time)] }, "demo.zip", now + 61).is_none());
    }
}
