//! A switch made before anything set up the tests' guard (TS-B16, plan 4.2). Every switch starts offline, whatever the
//! guard says, so a test that makes one before it asks testkit, or the app before it sets the saved switch, reaches
//! no host outside this PC. A test binary of its own: a binary's guard is set up at its first ask of testkit, once,
//! and this test must make its switches before that.

use std::sync::Arc;

use net::{Kind, Limits, Net, StandIn};

#[test]
fn a_switch_made_before_the_guard_is_set_up_starts_offline() {
    let guard_on = base::guard::is_on();
    let stand_in = Arc::new(StandIn::new());
    let net = Net::with_fetcher("2.0.0", stand_in.clone());
    // (the real client too, only asked whether it is offline: had it been online, a fetch could leave this PC)
    let web = Net::new("2.0.0");
    let refused = net.get("https://192.0.2.1/x", &Limits::default()).err();
    let mut c = testkit::checks();
    c.check(
        "net: a switch starts offline whatever the tests' guard says: one made before the guard is set up refuses a \
         host outside this PC before any connection",
        !guard_on
            && net.offline()
            && web.offline()
            && refused.as_ref().is_some_and(|e| e.kind == Kind::Offline)
            && stand_in.asked().is_empty(),
        &(guard_on, net.offline(), web.offline(), refused, stand_in.asked()),
    );
}
