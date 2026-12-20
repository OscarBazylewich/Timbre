//! Your playback devices as Windows lists them, which of them Equalizer APO is installed on, and which one is playing
//! now (app\switcher\devices.py). Windows' own reads (the registry's list of audio endpoints, APO's list of the
//! endpoints it's installed on, the default playback device) are winsys's: it gives them to the switcher through a
//! `DeviceReader`, and tests give a `StandIn`. What is done with them is here.
//!
//! A device here is what you'd call one. Windows can list one as several endpoints: Bluetooth earbuds twice (music,
//! and "… Hands-Free" for calls), and an old copy of a device can linger beside the new one (the same name, not
//! present). Those are one Device with several endpoint ids (guids), and APO's "Device:" section for it names them all.

use std::sync::{Arc, Mutex};

use base::words;

/// DeviceState values of an endpoint: in use, switched off in Windows' Sound settings, gone, unplugged. Hidden
/// endpoints carry extra flags beside these and are left out.
pub const ACTIVE: u32 = 1;
pub const DISABLED: u32 = 2;
pub const NOT_PRESENT: u32 = 4;
pub const UNPLUGGED: u32 = 8;
/// The end of a Bluetooth device's second endpoint's connection name, the one for calls.
pub const HANDS_FREE: &str = " Hands-Free";

/// One playback endpoint of Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    /// "{d3bfcd09-14ce-41c7-b4f5-e83278716021}", in lower case as Windows names its key.
    pub guid: String,
    /// What the output is: "Headphones", "Speakers", "Headset".
    pub name: String,
    /// What it's on: "EarPods", "Realtek(R) Audio", a Bluetooth name.
    pub conn: String,
    /// ACTIVE, NOT_PRESENT or UNPLUGGED.
    pub state: u32,
    /// Equalizer APO is installed on it.
    pub apo: bool,
}

impl Endpoint {
    pub fn new(guid: &str, name: &str, conn: &str, state: u32, apo: bool) -> Endpoint {
        Endpoint { guid: guid.to_owned(), name: name.to_owned(), conn: conn.to_owned(), state, apo }
    }
}

/// A device: the endpoints of one name and connection, and a Bluetooth device's Hands-Free one.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// "Headset|EarPods": how the settings know it (it stays the same when its endpoints change).
    pub key: String,
    pub name: String,
    pub conn: String,
    pub endpoints: Vec<Endpoint>,
}

impl Device {
    /// As Windows' Sound settings show it: "Headset (EarPods)".
    pub fn label(&self) -> String {
        if self.conn.is_empty() { self.name.clone() } else { format!("{} ({})", self.name, self.conn) }
    }

    pub fn guids(&self) -> Vec<String> {
        self.endpoints.iter().map(|e| e.guid.clone()).collect()
    }

    pub fn connected(&self) -> bool {
        self.endpoints.iter().any(|e| e.state == ACTIVE)
    }

    /// Is APO installed where it matters: on the endpoints connected now (else on every one), not counting a Bluetooth
    /// device's Hands-Free one (calls: music never plays there).
    pub fn apo(&self) -> bool {
        let main: Vec<&Endpoint> = self.endpoints.iter().filter(|e| !e.conn.ends_with(HANDS_FREE)).collect();
        let main = if main.is_empty() { self.endpoints.iter().collect() } else { main };
        let now: Vec<&&Endpoint> = main.iter().filter(|e| e.state == ACTIVE).collect();
        if now.is_empty() { main.iter().all(|e| e.apo) } else { now.iter().all(|e| e.apo) }
    }
}

/// Endpoints as devices: the same name and connection is one device; a "… Hands-Free" endpoint joins the device it
/// belongs to (the same connection without " Hands-Free", whatever its name). Connected devices first, then by name.
pub fn group(endpoints: &[Endpoint]) -> Vec<Device> {
    let mut order: Vec<&Endpoint> = endpoints.iter().collect();
    // (the music endpoints first, so the device a Hands-Free one joins is there before it)
    order.sort_by_key(|e| e.conn.ends_with(HANDS_FREE));
    let mut devices: Vec<Device> = Vec::new();
    for e in order {
        if let Some(base) = e.conn.strip_suffix(HANDS_FREE)
            && let Some(owner) = devices.iter_mut().find(|d| d.conn == base)
        {
            owner.endpoints.push(e.clone());
            continue;
        }
        let key = format!("{}|{}", e.name, e.conn);
        match devices.iter_mut().find(|d| d.key == key) {
            Some(d) => d.endpoints.push(e.clone()),
            None => {
                devices.push(Device { key, name: e.name.clone(), conn: e.conn.clone(), endpoints: vec![e.clone()] })
            }
        }
    }
    devices.sort_by_cached_key(|d| (!d.connected(), words::lower(&d.label())));
    devices
}

/// What winsys reads of one key under Windows' list of playback endpoints (MMDevices\Audio\Render).
#[derive(Clone, Debug, PartialEq)]
pub struct RenderKey {
    /// The key's name, the endpoint's id.
    pub id: String,
    /// Its DeviceState, when that is a number (a DWORD or QWORD value).
    pub state: Option<u32>,
    /// Under its Properties: the name "{a45c254e-df1c-4efd-8020-67d146a850e0},2" and the connection
    /// "{b3f8fa53-0004-438e-9003-51a46e139bfc},6", as text (none when missing).
    pub name: Option<String>,
    pub conn: Option<String>,
}

/// Every playback endpoint that could be used, with whether APO is on it: kept are the ones in use, gone and
/// unplugged (not switched off ones, nor hidden ones whose state carries Windows' extra flags) that have a name. APO
/// is on an endpoint when its list ("Child APOs") has a key named by its id, in any case.
pub fn endpoints_from(listed: &[RenderKey], apo_children: &[String]) -> Vec<Endpoint> {
    let apo: Vec<String> = apo_children.iter().map(|k| words::lower(k)).collect();
    listed
        .iter()
        .filter_map(|key| {
            let state = key.state.filter(|s| [ACTIVE, NOT_PRESENT, UNPLUGGED].contains(s))?;
            let name = key.name.as_deref().filter(|n| !n.is_empty())?;
            let guid = words::lower(&key.id);
            Some(Endpoint {
                apo: apo.contains(&guid),
                guid,
                name: name.to_owned(),
                conn: key.conn.clone().unwrap_or_default(),
                state,
            })
        })
        .collect()
}

/// The id of the device playing now from the id Windows gives its default playback device
/// ("{0.0.0.00000000}.{guid}"): the part after its last ".", in lower case. None for no id.
pub fn playing_id(endpoint_id: &str) -> Option<String> {
    if endpoint_id.is_empty() {
        return None;
    }
    Some(words::lower(endpoint_id.rfind('.').map_or(endpoint_id, |dot| &endpoint_id[dot + 1..])))
}

/// Where the switcher reads Windows' devices from: winsys in the app (the registry and Windows' audio service, read
/// again at each call), a StandIn in tests.
pub trait DeviceReader: Send {
    /// Every playback endpoint that could be used (endpoints_from).
    fn endpoints(&mut self) -> Vec<Endpoint>;
    /// The id of Windows' default playback device for music and videos (playing_id), or none (no device, or
    /// Windows' audio service didn't answer).
    fn playing(&mut self) -> Option<String>;
}

/// Devices for tests: endpoints and the device playing that a test changes while the switcher runs (a clone shares
/// them).
#[derive(Clone, Default)]
pub struct StandIn {
    pub endpoints: Arc<Mutex<Vec<Endpoint>>>,
    pub playing: Arc<Mutex<Option<String>>>,
}

impl StandIn {
    pub fn new(endpoints: Vec<Endpoint>, playing: Option<&str>) -> StandIn {
        StandIn {
            endpoints: Arc::new(Mutex::new(endpoints)),
            playing: Arc::new(Mutex::new(playing.map(str::to_owned))),
        }
    }

    /// The endpoints changed (a device plugged in, another endpoint seen).
    pub fn change(&self, change: impl FnOnce(&mut Vec<Endpoint>)) {
        change(&mut self.endpoints.lock().unwrap_or_else(|e| e.into_inner()));
    }

    pub fn set_playing(&self, guid: Option<&str>) {
        *self.playing.lock().unwrap_or_else(|e| e.into_inner()) = guid.map(str::to_owned);
    }
}

impl DeviceReader for StandIn {
    fn endpoints(&mut self) -> Vec<Endpoint> {
        self.endpoints.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn playing(&mut self) -> Option<String> {
        self.playing.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
