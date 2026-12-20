//! Playback devices: Windows' endpoints grouped as the devices you'd name (Bluetooth's Hands-Free and an old copy of a
//! device join it), and what winsys reads of Windows made endpoints and the device playing. Ported from
//! tests\switcher\test_devices.py's grouping (its two checks of this PC's own devices read Windows: winsys's).

use switcher::devices::{ACTIVE, NOT_PRESENT};
use switcher::{Endpoint, RenderKey, endpoints_from, group, playing_id};
use testkit::checks;

#[test]
fn endpoints_grouped() {
    let mut c = checks();
    let eps = [
        Endpoint::new("{1}", "Headphones", "Buds", NOT_PRESENT, true),
        Endpoint::new("{2}", "Headset", "Buds Hands-Free", NOT_PRESENT, false),
        Endpoint::new("{3}", "Speakers", "Realtek", NOT_PRESENT, false),
        Endpoint::new("{4}", "Speakers", "Realtek", ACTIVE, true),
        Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, false),
    ];
    let got: Vec<(String, Vec<String>, bool, bool)> =
        group(&eps).iter().map(|d| (d.label(), d.guids(), d.connected(), d.apo())).collect();
    let want = |label: &str, guids: &[&str], connected, apo| {
        (label.to_owned(), guids.iter().map(|g| (*g).to_owned()).collect::<Vec<_>>(), connected, apo)
    };
    c.check(
        "devices: Bluetooth's Hands-Free and an old copy of a device join it; connected ones first; APO is judged on \
         the endpoints in use, not Hands-Free",
        got == [
            want("Headset (EarPods)", &["{5}"], true, false),
            want("Speakers (Realtek)", &["{3}", "{4}"], true, true),
            want("Headphones (Buds)", &["{1}", "{2}"], false, true),
        ],
        &got,
    );
}

#[test]
fn what_windows_lists_made_endpoints() {
    let mut c = checks();
    let key = |id: &str, state: Option<u32>, name: Option<&str>, conn: Option<&str>| RenderKey {
        id: id.to_owned(),
        state,
        name: name.map(str::to_owned),
        conn: conn.map(str::to_owned),
    };
    let listed = [
        key("{AAA-1}", Some(1), Some("Headphones"), Some("Buds")),
        key("{BBB-2}", Some(2), Some("Speakers"), Some("Realtek")),
        key("{CCC-3}", Some(4), Some("Headset"), None),
        key("{DDD-4}", Some(8), Some("Line"), Some("")),
        key("{EEE-5}", Some(0x1000_0001), Some("Hidden"), Some("x")),
        key("{FFF-6}", None, Some("No state"), Some("x")),
        key("{GGG-7}", Some(1), None, Some("No name")),
    ];
    let got: Vec<(String, String, u32, bool)> = endpoints_from(&listed, &["{aaa-1}".to_owned(), "{CCC-3}".to_owned()])
        .into_iter()
        .map(|e| (e.guid, e.conn, e.state, e.apo))
        .collect();
    let want: Vec<(String, String, u32, bool)> = vec![
        ("{aaa-1}".into(), "Buds".into(), 1, true),
        ("{ccc-3}".into(), String::new(), 4, true),
        ("{ddd-4}".into(), String::new(), 8, false),
    ];
    c.check(
        "devices: Windows' playback endpoints in use, gone or unplugged with a name are kept (switched off ones, \
         hidden ones and nameless ones left out), their ids in lower case, APO on them by its list in any case",
        got == want,
        &got,
    );
    let playing =
        [playing_id("{0.0.0.00000000}.{D3BFCD09-14CE-41C7-B4F5-E83278716021}"), playing_id("{abc}"), playing_id("")];
    c.check(
        "devices: the device playing is the end of Windows' id after its last \".\", in lower case; no id, none",
        playing == [Some("{d3bfcd09-14ce-41c7-b4f5-e83278716021}".to_owned()), Some("{abc}".to_owned()), None],
        &playing,
    );
}
