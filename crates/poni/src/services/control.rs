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
    pub devices: Vec<Device>,
    /// `None`: this PC has no such radio, or Windows would not say.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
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
            if let Cmd::SetVolume(_) = cmd {
                while let Ok(next) = rx.try_recv() {
                    if matches!(next, Cmd::SetVolume(_)) { cmd = next; }
                    else { let _ = run(&cmd); cmd = next; break; }
                }
            }
            let quiet = matches!(cmd, Cmd::SetVolume(_) | Cmd::ToggleMute);
            if let Err(e) = run(&cmd) { crate::pwarn!("control: {e}"); }
            if !quiet { sink.send(AppEvent::Control(state())); }
        }
    }).is_ok() { *slot = Some(tx); }
}

fn run(cmd: &Cmd) -> windows::core::Result<()> {
    match cmd {
        Cmd::Refresh => {}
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

fn radio_on(kind: RadioKind) -> Option<bool> {
    let all = radios().ok()?;
    let mut mine = all.iter().filter(|r| r.Kind().is_ok_and(|k| k == kind));
    mine.next().map(|r| r.State().is_ok_and(|s| s == RadioState::On))
}

fn state() -> ControlState {
    ControlState { devices: devices(), wifi: radio_on(RadioKind::WiFi), bluetooth: radio_on(RadioKind::Bluetooth) }
}
