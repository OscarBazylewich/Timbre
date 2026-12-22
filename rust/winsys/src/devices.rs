//! Windows' playback devices for the switcher (app\switcher\devices.py's reads): the endpoints listed under
//! MMDevices\Audio\Render, the ones Equalizer APO is installed on (its "Child APOs" key), and the device playing now
//! (Windows' default playback device for music and videos, asked of Windows' audio service through COM). Everything here
//! only reads. What the switcher makes of them is switcher::devices.

use std::cell::RefCell;
use std::sync::Arc;

use switcher::devices::{DeviceReader, Endpoint, RenderKey, endpoints_from, playing_id};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};

use crate::registry::{Hive, Registry};

/// Windows' list of playback endpoints, one key per endpoint (HKLM).
pub const RENDER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
/// Equalizer APO's list of the endpoints its Configurator installed it on: one key per endpoint (HKLM).
pub const CHILD_APOS: &str = r"SOFTWARE\EqualizerAPO\Child APOs";
/// Under an endpoint's Properties: what the output is ("Headphones", "Speakers", "Headset").
pub const NAME_PROPERTY: &str = "{a45c254e-df1c-4efd-8020-67d146a850e0},2";
/// Under an endpoint's Properties: what it is on ("EarPods", "Realtek(R) Audio", a Bluetooth name).
pub const CONN_PROPERTY: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6";

/// What the registry lists of each playback endpoint, as 1.7.17 read it: an endpoint whose key or Properties key
/// can't be opened is left out; DeviceState counts when it is a number (a DWORD or a QWORD that fits 32 bits); the
/// name and the connection as Python's str() of a value that isn't empty (an empty one, or 0, as none).
pub fn render_keys(registry: &dyn Registry) -> Vec<RenderKey> {
    let Some(ids) = registry.subkeys(Hive::LocalMachine, RENDER) else { return Vec::new() };
    ids.into_iter()
        .filter_map(|id| {
            let key = format!("{RENDER}\\{id}");
            let properties = format!("{key}\\Properties");
            if !registry.has_key(Hive::LocalMachine, &key) || !registry.has_key(Hive::LocalMachine, &properties) {
                return None;
            }
            let state = registry
                .value(Hive::LocalMachine, &key, "DeviceState")
                .and_then(|v| v.int())
                .and_then(|n| u32::try_from(n).ok());
            let text = |name: &str| {
                registry.value(Hive::LocalMachine, &properties, name).filter(|v| v.truthy()).map(|v| v.py_str())
            };
            Some(RenderKey { state, name: text(NAME_PROPERTY), conn: text(CONN_PROPERTY), id })
        })
        .collect()
}

/// The names of Equalizer APO's "Child APOs" keys (none when the key isn't there).
pub fn apo_children(registry: &dyn Registry) -> Vec<String> {
    registry.subkeys(Hive::LocalMachine, CHILD_APOS).unwrap_or_default()
}

/// COM on the thread that asks, and Windows' audio device service, kept for that thread's later asks.
struct Audio {
    // (dropped before COM is let go on the thread: fields drop in this order)
    devices: IMMDeviceEnumerator,
    _com: Com,
}

/// COM set up on this thread; let go when the thread ends, if this set it up (a thread whose COM was already set up
/// another way keeps it).
struct Com {
    ours: bool,
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.ours {
            // SAFETY: once for the CoInitializeEx that succeeded on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

thread_local! {
    static AUDIO: RefCell<Option<Audio>> = const { RefCell::new(None) };
}

fn audio() -> Option<Audio> {
    // SAFETY: plain calls; COM's state is this thread's.
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        // (already set up on this thread in another mode: usable as it is)
        let com = Com { ours: hr.is_ok() };
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            return None;
        }
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        Some(Audio { devices, _com: com })
    }
}

/// What `ask` hears of a service kept in `slot`: made by `make` when there is none, and let go after an error, so the
/// next ask makes it again. None: no service, an error, or its own answer "none".
fn asked<S, T, E>(
    slot: &mut Option<S>,
    make: impl FnOnce() -> Option<S>,
    ask: impl FnOnce(&S) -> Result<Option<T>, E>,
) -> Option<T> {
    if slot.is_none() {
        *slot = make();
    }
    match ask(slot.as_ref()?) {
        Ok(answer) => answer,
        Err(_) => {
            *slot = None;
            None
        }
    }
}

/// The id Windows gives its default playback device for music and videos ("{0.0.0.00000000}.{guid}"), or None (no
/// playback device, or the audio service didn't answer). The audio service is made once per thread that asks (the
/// poll's, and Remove's) and made again after any error, as the service may have restarted.
pub fn default_endpoint_id() -> Option<String> {
    AUDIO.with(|cell| {
        // SAFETY: plain calls on this thread's COM objects; the id's text is freed by take_com_text.
        asked(&mut cell.borrow_mut(), audio, |a| unsafe {
            a.devices
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .and_then(|device| device.GetId())
                .map(|id| crate::win::take_com_text(id))
        })
    })
}

/// The switcher's reader of this PC's devices: the registry read again at each call, and the device playing asked of
/// Windows on the calling thread.
pub struct WindowsDevices {
    registry: Arc<dyn Registry>,
    playing: fn() -> Option<String>,
}

impl WindowsDevices {
    pub fn new(registry: Arc<dyn Registry>) -> WindowsDevices {
        WindowsDevices { registry, playing: default_endpoint_id }
    }

    /// With another answer for the device playing (tests).
    pub fn with_playing(registry: Arc<dyn Registry>, playing: fn() -> Option<String>) -> WindowsDevices {
        WindowsDevices { registry, playing }
    }
}

impl DeviceReader for WindowsDevices {
    fn endpoints(&mut self) -> Vec<Endpoint> {
        endpoints_from(&render_keys(&*self.registry), &apo_children(&*self.registry))
    }

    fn playing(&mut self) -> Option<String> {
        (self.playing)().and_then(|id| playing_id(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_audio_service_is_made_again_after_an_error() {
        let mut c = testkit::checks();
        let (mut slot, mut made) = (None, 0);
        // (each ask: what the service answers; the answers name the service that gave them, by its number)
        let answers = [Err("the service restarted"), Ok(true), Ok(true), Ok(false), Ok(true)];
        let got = answers.map(|answer| {
            let make = || {
                made += 1;
                Some(made)
            };
            asked(&mut slot, make, |service: &i32| answer.map(|device| device.then_some(*service)))
        });
        let mut none = None;
        let unmade = asked(&mut none, || None::<i32>, |_| Ok::<Option<i32>, ()>(Some(1)));
        c.check(
            "devices: after an error Windows' audio service is made again at the next ask, and kept while it answers \
             (no device is an answer); none while it can't be made",
            got == [None, Some(2), Some(2), None, Some(2)] && made == 2 && unmade.is_none(),
            &(got, made, unmade),
        );
        c.done();
    }
}
