//! A site on a local network address (tests\eq\test_downloads_hostile.py's test_a_site_on_a_local_network_address,
//! ported): the tests never connect past this PC, so the guard refuses it, and keeps the refusal as it keeps a refused
//! write. A test program of its own: the refusal comes from one of the lists' threads, which no test is named after,
//! so the guard would give it to whichever test's checks finish first, a test running beside this one too.

mod lists_kit;

use databases::{ListFiles, Lists, Site};
use lists_kit::*;
use testkit::{checks, session};

#[test]
fn test_a_site_on_a_local_network_address() {
    let mut c = checks();
    // (a site in the lists can point the app at an address of the local network: the list fails as any list that
    // can't be loaded, and nothing is written)
    let folder = session().folder("local network");
    let net = net::Net::new("2.0.0");
    net.set_offline(false);
    let lists = Lists::new(ListFiles::in_folder(&folder), net, TestClock::at(FIXED_TIME));
    let site = Site::new("LAN", "LAN", "http://192.168.1.1/");
    let before: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).collect();
    let since = base::guard::refusals();
    lists.refresh_now(&[site], true);
    // (expected here: taken, so this test doesn't fail at its end for it)
    let refused: Vec<String> = base::guard::take_blocked_if(|b| b.number > since).into_iter().map(|b| b.what).collect();
    let state = lists.status();
    let err = state.sites.iter().find(|s| s.url == "http://192.168.1.1/").and_then(|s| s.error.clone());
    let made: Vec<_> =
        std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.file_name()).filter(|n| !before.contains(n)).collect();
    c.check(
        "downloads: a site on a local network address that can't be reached is that list's error, nothing written \
         but the lists' own file",
        err.as_deref() == Some("test guard: a connection to a host outside this PC (192.168.1.1)")
            && refused == ["a connection to a host outside this PC (192.168.1.1)"]
            && made.iter().all(|n| n == "databases.json"),
        &(err, refused, made),
    );
}
