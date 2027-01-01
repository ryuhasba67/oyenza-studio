//! The Control tab's hands: master volume and mute, the output device, and
//! the Wi-Fi and Bluetooth radios. One worker thread does the COM and WinRT
//! calls so the island never waits on them; it reports back with
//! `AppEvent::Control`. The volume bar itself follows `AppEvent::Volume`.

use crate::events::{AppEvent, EventSink};
use crate::services::http::MtaGuard;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use windows::core::{GUID, HRESULT, PCWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlState {
    pub mic_muted: Option<bool>,
    pub sessions: Vec<Session>,
    pub devices: Vec<Device>,
    /// `None`: this PC has no such radio, or Windows would not say.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub level: f32,
    pub muted: bool,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Step(bool),
    ToggleMic,
    Mix(String, Option<f32>),
    Refresh,
    WatchRadios,
    SetVolume(f32),
    ToggleMute,
    SetDevice(String),
    ToggleWifi,
    ToggleBluetooth,
}

static TX: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
static SINK: OnceLock<EventSink> = OnceLock::new();

/// Remember the event sink when Control is first needed. A worker exists
/// only during a burst of requests; it exits after the last request settles.
pub fn start(sink: EventSink) {
    let _ = SINK.set(sink);
}

pub fn send(cmd: Cmd) {
    let Some(sink) = SINK.get() else { return };
    let Ok(mut slot) = TX.lock() else { return };
    if let Some(tx) = slot.as_ref() {
        if tx.send(cmd.clone()).is_ok() { return; }
    }
    let (tx, rx) = mpsc::channel();
    if tx.send(cmd).is_err() { return; }
    let sink = sink.clone();
    if std::thread::Builder::new().name("poni-control".into()).spawn(move || {
        let _com = MtaGuard::new();
        loop {
            // A short grace period reuses COM during a slider drag. After
            // ten seconds without a command, the worker and COM go away.
            let mut cmd = match rx.recv_timeout(std::time::Duration::from_secs(10)) {
                Ok(cmd) => cmd,
                Err(_) => {
                    let Ok(mut slot) = TX.lock() else { return };
                    match rx.try_recv() {
                        Ok(cmd) => cmd,
                        Err(_) => { *slot = None; return; }
                    }
                }
            };
            // Keep the newest slider position without discarding another session's command.
            while matches!(cmd, Cmd::SetVolume(_) | Cmd::Mix(_, Some(_)) | Cmd::Refresh) {
                let Ok(next) = rx.try_recv() else { break };
                let same = match (&cmd, &next) {
                    (Cmd::SetVolume(_), Cmd::SetVolume(_)) | (Cmd::Refresh, Cmd::Refresh) => true,
                    (Cmd::Mix(a, Some(_)), Cmd::Mix(b, Some(_))) => a == b,
                    _ => false,
                };
                if !same { apply(&cmd, &sink); }
                cmd = next;
            }
            apply(&cmd, &sink);
        }
    }).is_ok() { *slot = Some(tx); }
}

fn apply(cmd: &Cmd, sink: &EventSink) {
    if let Err(e) = run(cmd, sink) { crate::pwarn!("control: {e}"); }
    // Audio feedback comes from the endpoint or the session we just changed.
    // Don't enumerate devices and query both radios for every drag sample.
    if !matches!(cmd, Cmd::Mix(..) | Cmd::SetVolume(_) | Cmd::ToggleMute | Cmd::Step(_)) {
        sink.send(AppEvent::Control(state()));
    }
}

fn run(cmd: &Cmd, sink: &EventSink) -> windows::core::Result<()> {
    match cmd {
        Cmd::Refresh => {}
        Cmd::WatchRadios => {
            let mut watch = RadioWatch(Vec::new());
            for radio in radios().unwrap_or_default() {
                let sink = sink.clone();
                let handler = windows::Foundation::TypedEventHandler::new(move |_, _| {
                    sink.send(AppEvent::AudioDevicesChanged);
                    Ok(())
                });
                if let Ok(token) = radio.StateChanged(&handler) { watch.0.push((radio, token)); }
            }
            sink.send(AppEvent::RadioWatch(watch));
        }
        Cmd::Step(up) => unsafe {
            let e = endpoint()?;
            if *up { e.VolumeStepUp(std::ptr::null())?; }
            else { e.VolumeStepDown(std::ptr::null())?; }
            if e.GetMute()?.as_bool() { e.SetMute(false, std::ptr::null())?; }
        },
        Cmd::ToggleMic => unsafe {
            let mic = microphone()?;
            mic.SetMute(!mic.GetMute()?.as_bool(), std::ptr::null())?;
        },
        Cmd::Mix(id, level) => {
            for (key, _, volume) in sessions()? {
                if key != *id { continue; }
                unsafe {
                    if let Some(v) = level {
                        volume.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null())?;
                        volume.SetMute(false, std::ptr::null())?;
                    } else {
                        volume.SetMute(!volume.GetMute()?.as_bool(), std::ptr::null())?;
                    }
                    sink.send(AppEvent::MixerLevel {
                        id: key, level: volume.GetMasterVolume()?, muted: volume.GetMute()?.as_bool(),
                    });
                }
                break;
            }
        }
        Cmd::SetVolume(v) => {
            let e = endpoint()?;
            // SAFETY: A null event context is allowed.
            unsafe {
                e.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null())?;
                if *v > 0.0 {
                    e.SetMute(false, std::ptr::null())?;
                }
            }
        }
        Cmd::ToggleMute => {
            let e = endpoint()?;
            // SAFETY: Plain calls on a live endpoint.
            unsafe {
                let muted = e.GetMute()?.as_bool();
                e.SetMute(!muted, std::ptr::null())?;
            }
        }
        Cmd::SetDevice(id) => set_default(id)?,
        Cmd::ToggleWifi => toggle(RadioKind::WiFi)?,
        Cmd::ToggleBluetooth => toggle(RadioKind::Bluetooth)?,
    }
    Ok(())
}

fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: COM is initialised on this thread.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: Plain COM calls.
    unsafe {
        let device = enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        device.Activate(CLSCTX_ALL, None)
    }
}

fn id_of(device: &IMMDevice) -> Option<String> {
    // SAFETY: The string is ours once returned, and freed after the copy.
    unsafe {
        let raw = device.GetId().ok()?;
        let id = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        id
    }
}

fn devices() -> Vec<Device> {
    let list = || -> windows::core::Result<Vec<Device>> {
        // SAFETY: Plain COM calls on live objects.
        unsafe {
            let all = enumerator()?;
            let current = all.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| id_of(&d));
            let active = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let mut found = Vec::new();
            for i in 0..active.GetCount()? {
                let device = active.Item(i)?;
                let Some(id) = id_of(&device) else { continue };
                let store = device.OpenPropertyStore(STGM_READ)?;
                // PROPVARIANT turns itself into text (a VT_LPWSTR here) and
                // clears itself when dropped.
                let name = store.GetValue(&PKEY_Device_FriendlyName)?.to_string();
                found.push(Device { current: current.as_deref() == Some(id.as_str()), id, name });
            }
            Ok(found)
        }
    };
    list().unwrap_or_default()
}

// Undocumented, but the one way every sound switcher sets the default output.
// Only the last method is called; the others hold their vtable slots.
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    unsafe fn slot0(&self) -> HRESULT;
    unsafe fn slot1(&self) -> HRESULT;
    unsafe fn slot2(&self) -> HRESULT;
    unsafe fn slot3(&self) -> HRESULT;
    unsafe fn slot4(&self) -> HRESULT;
    unsafe fn slot5(&self) -> HRESULT;
    unsafe fn slot6(&self) -> HRESULT;
    unsafe fn slot7(&self) -> HRESULT;
    unsafe fn slot8(&self) -> HRESULT;
    unsafe fn slot9(&self) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn set_default(id: &str) -> windows::core::Result<()> {
    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the calls.
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            policy.set_default(PCWSTR(wide.as_ptr()), role).ok()?;
        }
    }
    Ok(())
}

fn radios() -> windows::core::Result<Vec<Radio>> {
    if Radio::RequestAccessAsync()?.get()? != RadioAccessStatus::Allowed {
        return Ok(Vec::new());
    }
    Ok(Radio::GetRadiosAsync()?.get()?.into_iter().collect())
}

fn toggle(kind: RadioKind) -> windows::core::Result<()> {
    for radio in radios()? {
        if radio.Kind()? == kind {
            let next = if radio.State()? == RadioState::On { RadioState::Off } else { RadioState::On };
            radio.SetStateAsync(next)?.get()?;
        }
    }
    Ok(())
}

pub struct RadioWatch(Vec<(Radio, windows::Foundation::EventRegistrationToken)>);
impl Drop for RadioWatch {
    fn drop(&mut self) {
        for (radio, token) in self.0.drain(..) { let _ = radio.RemoveStateChanged(token); }
    }
}

fn radio_on(all: &[Radio], kind: RadioKind) -> Option<bool> {
    let mut mine = all.iter().filter(|r| r.Kind().is_ok_and(|k| k == kind));
    mine.next().map(|r| r.State().is_ok_and(|s| s == RadioState::On))
}

fn microphone() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        enumerator()?.GetDefaultAudioEndpoint(windows::Win32::Media::Audio::eCapture, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

// Keep COM objects on the worker. Session IDs distinguish streams from the same process.
fn sessions() -> windows::core::Result<Vec<(String, u32, windows::Win32::Media::Audio::ISimpleAudioVolume)>> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, IAudioSessionManager2, AudioSessionStateExpired};
    unsafe {
        let device = enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut result = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(session) = list.GetSession(i) else { continue };
            if session.GetState().ok() == Some(AudioSessionStateExpired) { continue; }
            let Ok(control) = session.cast::<IAudioSessionControl2>() else { continue };
            let Ok(raw) = control.GetSessionInstanceIdentifier() else { continue };
            let id = raw.to_string();
            CoTaskMemFree(Some(raw.0.cast()));
            if let (Ok(id), Ok(pid), Ok(volume)) = (id, control.GetProcessId(), session.cast()) {
                result.push((id, pid, volume));
            }
        }
        Ok(result)
    }
}

fn state() -> ControlState {
    let mic_muted = microphone().ok().and_then(|m| unsafe { m.GetMute().ok() }).map(|v| v.as_bool());
    let sessions = sessions().unwrap_or_default().into_iter().filter_map(|(id, pid, volume)| {
        let name = if pid == 0 { "System sounds".into() } else { super::sysmon::app_name(pid).unwrap_or_else(|| format!("App {pid}")) };
        unsafe { Some(Session { id, name, level: volume.GetMasterVolume().ok()?, muted: volume.GetMute().ok()?.as_bool() }) }
    }).collect();
    let all = radios().unwrap_or_default();
    ControlState { mic_muted, sessions, devices: devices(), wifi: radio_on(&all, RadioKind::WiFi), bluetooth: radio_on(&all, RadioKind::Bluetooth) }
}
