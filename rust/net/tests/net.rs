//! Online / Offline (tests\app\test_net.py, ported) and the switch's own rules: one switch for the whole app, its
//! listeners told at each change, the offline words, and the stand-in the other parts' tests fetch through.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use net::{Answer, Kind, Limits, Net, NetError, Page, StandIn};
use testkit::checks;

fn says(net: &Net, what: Option<&str>) -> Option<String> {
    net.check(what).err().map(|e| e.words)
}

#[test]
fn test_offline_nothing_fetched() {
    let mut c = checks();
    // (the tests start offline: a Net made while the tests' guard is on is offline until a test goes online. Had the
    // switch let it through, the only address tried would be 127.0.0.1:9, on this PC, refused at once. The service's
    // answer to a download asked while offline is the studio's to check: its unit ports that part)
    let stand_in = Arc::new(StandIn::new());
    let net = Net::with_fetcher("2.0.0", stand_in.clone());
    let was_offline = net.offline();
    let said = net.get("https://127.0.0.1:9/never", &Limits::default()).err();
    c.check(
        "studio: offline, nothing is fetched from the internet (said plainly, before any connection)",
        was_offline
            && said.as_ref().is_some_and(|e| {
                e.kind == Kind::Offline && e.words == "Offline. Untick Offline in Settings to download."
            })
            && stand_in.asked().is_empty()
            && says(&net, None).as_deref() == Some("Offline. Untick Offline in Settings to download.")
            && says(&net, Some("The list")).as_deref()
                == Some("The list: Offline. Untick Offline in Settings to download."),
        &(was_offline, said, stand_in.asked()),
    );
}

#[test]
fn the_switch_tells_every_listener() {
    let mut c = checks();
    let net = Net::with_fetcher("2.0.0", Arc::new(StandIn::new()));
    let told = Arc::new(Mutex::new(Vec::new()));
    let gone_calls = Arc::new(AtomicUsize::new(0));
    let t = told.clone();
    net.on_change(move |off| {
        t.lock().unwrap().push(off);
        true
    });
    let g = gone_calls.clone();
    // (a window that's gone answers false: it is let go)
    net.on_change(move |_| {
        g.fetch_add(1, Ordering::SeqCst);
        false
    });
    let same = net.clone();
    net.set_offline(false);
    net.set_offline(false);
    same.set_offline(true);
    net.set_offline(false);
    c.check(
        "net: the switch is one for the whole app; each change tells every listener once, a repeat tells none, and a \
         listener that is gone is let go",
        *told.lock().unwrap() == [false, true, false] && gone_calls.load(Ordering::SeqCst) == 1 && !same.offline(),
        &(told.lock().unwrap().clone(), gone_calls.load(Ordering::SeqCst)),
    );
    c.check(
        "net: a link to a website while offline says how to open it",
        net::OFFLINE_WEBSITES == "Offline: untick Offline in Settings to open websites",
        &net::OFFLINE_WEBSITES,
    );
}

#[test]
fn the_stand_in_serves_what_a_test_gives_it() {
    let mut c = checks();
    let stand_in = Arc::new(StandIn::new());
    stand_in.page("https://a.test/", "page");
    stand_in.moved("https://b.test/", "moved", "https://c.test/new/");
    stand_in.fails("https://d.test/", Kind::Status(403), "HTTP Error 403: Forbidden");
    let net = Net::with_fetcher("2.0.0", stand_in.clone());
    net.set_offline(false);
    let got: Vec<Result<Page, NetError>> = ["https://a.test/", "https://b.test/", "https://d.test/", "https://e.test/"]
        .iter()
        .map(|u| net.get(u, &Limits::default()))
        .collect();
    c.check(
        "net: the tests' stand-in answers each address as the test says (a page, a page that moved, a refusal), and \
         \"no internet in the tests\" for any other",
        got[0] == Ok(Page { text: "page".into(), url: "https://a.test/".into() })
            && got[1] == Ok(Page { text: "moved".into(), url: "https://c.test/new/".into() })
            && got[2].as_ref().err().and_then(NetError::status) == Some(403)
            && got[3].as_ref().err().map(|e| e.words.as_str()) == Some("no internet in the tests")
            && stand_in.asked().len() == 4,
        &got,
    );
    stand_in.answer(
        "https://big.test/",
        Answer::Page(Page { text: "x".repeat(2_000_001), url: "https://big.test/".into() }),
    );
    let big = net.get("https://big.test/", &Limits { size: 2_000_000, ..Limits::default() });
    c.check(
        "net: a stand-in's page past the size limit is refused as a real one is",
        big.as_ref().err().map(|e| e.words.as_str()) == Some("file is too large (over 2 MB)"),
        &big.err(),
    );
    // (held: a fetch waits until the test lets it go, and the test knows it waits)
    stand_in.hold();
    let n2 = net.clone();
    let waiting = std::thread::spawn(move || n2.get("https://a.test/", &Limits::default()));
    let held = stand_in.wait_for_waiting(1, testkit::seconds(5.0));
    stand_in.release();
    let after = waiting.join().unwrap();
    c.check(
        "net: the stand-in can hold a fetch until the test lets it go",
        held.is_ok() && after.is_ok(),
        &(held, after),
    );
}
