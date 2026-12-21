//! This PC's playback devices for the switcher (tests\switcher\test_devices.py's live reads, and devices.py's reading
//! of the registry checked against 1.7.17's own over a stand-in registry: the fixture's "devices"). Everything here
//! only reads; a PC with no playback device at all passes too.

mod common;

use std::sync::Arc;

use base::pyjson::Value as J;
use common::*;
use switcher::devices::{DeviceReader, endpoints_from};
use testkit::checks;
use winsys::devices::{
    CHILD_APOS, CONN_PROPERTY, NAME_PROPERTY, RENDER, WindowsDevices, apo_children, default_endpoint_id, render_keys,
};
use winsys::registry::{
    Hive, REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_QWORD, REG_SZ, Registry, StandIn, Windows, sz_bytes,
};

/// A stand-in value of the fixture ([kind, value]) put in the stand-in registry.
fn put(r: &StandIn, key: &str, name: &str, v: &J) {
    let l = list(v);
    let (kind, value) = (text(&l[0]), &l[1]);
    let (k, bytes) = match kind {
        "sz" => (REG_SZ, sz_bytes(text(value))),
        "expand_sz" => (REG_EXPAND_SZ, sz_bytes(text(value))),
        "dword" => (REG_DWORD, (int(value) as u32).to_le_bytes().to_vec()),
        "qword" => (REG_QWORD, (int(value) as u64).to_le_bytes().to_vec()),
        "multi_sz" => {
            let mut units: Vec<u16> = Vec::new();
            for s in list(value) {
                units.extend(text(s).encode_utf16());
                units.push(0);
            }
            units.push(0);
            (REG_MULTI_SZ, units.iter().flat_map(|u| u.to_le_bytes()).collect())
        }
        "binary" => {
            let hex = text(value);
            (REG_BINARY, (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect())
        }
        other => panic!("a kind of value: {other}"),
    };
    r.put(Hive::LocalMachine, key, name, k, &bytes);
}

fn stand_in_pc() -> StandIn {
    let d = part("devices");
    let r = StandIn::new();
    r.make_key(Hive::LocalMachine, RENDER);
    for e in list(d.get("endpoints").unwrap()) {
        let l = list(e);
        let key = format!(r"{RENDER}\{}", text(&l[0]));
        r.make_key(Hive::LocalMachine, &key);
        if !l[1].is_null() {
            put(&r, &key, "DeviceState", &l[1]);
        }
        if l[4].as_bool() == Some(true) {
            let props = format!(r"{key}\Properties");
            r.make_key(Hive::LocalMachine, &props);
            if !l[2].is_null() {
                put(&r, &props, NAME_PROPERTY, &l[2]);
            }
            if !l[3].is_null() {
                put(&r, &props, CONN_PROPERTY, &l[3]);
            }
        }
    }
    for child in list(d.get("child_apos").unwrap()) {
        r.make_key(Hive::LocalMachine, &format!(r"{CHILD_APOS}\{}", text(child)));
    }
    r
}

#[test]
fn endpoints_read_as_1717_read_them() {
    let mut c = checks();
    let r = stand_in_pc();
    let got: Vec<(String, String, String, i64, bool)> = endpoints_from(&render_keys(&r), &apo_children(&r))
        .into_iter()
        .map(|e| (e.guid, e.name, e.conn, i64::from(e.state), e.apo))
        .collect();
    let want: Vec<(String, String, String, i64, bool)> = list(part("devices").get("read").unwrap())
        .iter()
        .map(|e| {
            let l = list(e);
            (
                text(&l[0]).to_owned(),
                text(&l[1]).to_owned(),
                text(&l[2]).to_owned(),
                int(&l[3]),
                l[4].as_bool().unwrap(),
            )
        })
        .collect();
    c.check(
        "devices: the playback endpoints read from the registry as switcher\\devices.py read them (states as numbers \
         only, no Properties key or no name left out, names and connections as Python's str(), APO's list in any case)",
        got == want,
        &(&got, &want),
    );
    let mut reader = WindowsDevices::with_playing(Arc::new(stand_in_pc()), || {
        Some("{0.0.0.00000000}.{0A1B2C3D-0000-0000-0000-000000000001}".to_owned())
    });
    let mut nothing = WindowsDevices::with_playing(Arc::new(StandIn::new()), || None);
    c.check(
        "devices: the switcher's reader gives the endpoints and the device playing (the end of Windows' id, in lower \
         case); with no list and no device, none",
        reader.endpoints().len() == want.len()
            && reader.playing().as_deref() == Some("{0a1b2c3d-0000-0000-0000-000000000001}")
            && nothing.endpoints().is_empty()
            && nothing.playing().is_none(),
        &"",
    );
}

#[test]
fn this_pc_read() {
    let mut c = checks();
    // (read only: this PC's own list, whatever it holds)
    let registry = Windows;
    let eps = endpoints_from(&render_keys(&registry), &apo_children(&registry));
    let listed = registry.subkeys(Hive::LocalMachine, RENDER).map_or(0, |k| k.len());
    c.check(
        "devices: this PC's playback devices are read",
        eps.iter().all(|e| e.guid.starts_with('{')) && (!eps.is_empty() || listed == 0),
        &(eps.len(), listed),
    );
    let playing = default_endpoint_id().and_then(|id| switcher::devices::playing_id(&id));
    c.check(
        "devices: the device playing is Windows' default one, one of this PC's (or none)",
        playing.as_ref().is_none_or(|p| p.starts_with('{') && eps.iter().any(|e| &e.guid == p)),
        &playing,
    );
    // (each thread that asks has Windows' audio service of its own, and asks it again: the same answer)
    let from_threads: Vec<Option<String>> =
        (0..2).map(|_| std::thread::spawn(default_endpoint_id).join().expect("a thread")).collect();
    let again = default_endpoint_id().and_then(|id| switcher::devices::playing_id(&id));
    c.check(
        "devices: the device playing is asked of Windows from any thread (the poll's, Remove's), again and again",
        from_threads.iter().all(|t| t.as_deref().and_then(switcher::devices::playing_id) == playing)
            && again == playing,
        &(from_threads, again),
    );
}
