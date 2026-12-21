//! The web client against a server on this PC (tests\eq\test_downloads_hostile.py's and test_databases.py's checks of
//! databases._get, ported): only web addresses, also after a site's own redirect; a slow site ends within its time; a
//! file past the size limit is refused with the limit; the User-Agent; HTTP errors told apart; a redirect loop ends;
//! offline, nothing connects. Nothing reaches the internet: the tests' guard lets the client reach this PC only, and a
//! connection it refuses fails the test that tried.

mod child;
mod server;

use std::sync::Arc;
use std::time::{Duration, Instant};

use child::helper;
use net::{Limits, Net, StandIn, Web};
use server::{Reply, Server};
use testkit::checks;

fn online() -> Net {
    let net = Net::new("2.0.0");
    net.set_offline(false);
    net
}

fn said(r: Result<net::Page, net::NetError>) -> String {
    match r {
        Ok(p) => format!("fetched {}", p.url),
        Err(e) => e.words,
    }
}

#[test]
fn test_only_web_addresses_are_fetched() {
    let mut c = checks();
    // (a site's config named the folders and the phone book: file://server/share/ made Windows connect to that server)
    let stand_in = Arc::new(StandIn::new());
    let net = Net::with_fetcher("2.0.0", stand_in.clone());
    net.set_offline(false);
    let mut words = Vec::new();
    for url in [
        "file://attacker.example/share/x.json",
        "file:///C:/Windows/win.ini",
        "ftp://x.example/a",
        "data:text/plain,hi",
        "javascript:alert(1)",
        "\\\\host\\share\\x",
    ] {
        words.push(said(net.get(url, &Limits::default())));
    }
    c.check(
        "downloads: an address that is not http or https is refused before anything is opened",
        words.iter().all(|w| w.split(':').next() == Some("not a web address")) && stand_in.asked().is_empty(),
        &(words, stand_in.asked()),
    );
    let ok = Server::start(|_| Reply::ok("the page"));
    let target = ok.url("/ok");
    let redirects = Server::start(move |path| match path {
        "/file" => Reply::redirect(302, "file://attacker.example/share/"),
        "/ftp" => Reply::redirect(302, "ftp://a.example/x"),
        "/data" => Reply::redirect(302, "data:text/plain,hi"),
        _ => Reply::redirect(302, &target),
    });
    let net = online();
    let sent: Vec<String> =
        ["/file", "/ftp", "/ok"].iter().map(|p| said(net.get(&redirects.url(p), &Limits::default()))).collect();
    c.check(
        "downloads: a redirect is followed to a web address only",
        sent[0].starts_with("<urlopen error the site sent the app to an address that is not a web page (file://")
            && sent[1].starts_with("<urlopen error the site sent the app to an address that is not a web page (ftp://")
            && sent[2] == format!("fetched {}", ok.url("/ok")),
        &sent,
    );
    let data = said(net.get(&redirects.url("/data"), &Limits::default()));
    c.check(
        "downloads: the opener has no handler for files, ftp or data addresses",
        data.starts_with("<urlopen error the site sent the app to an address that is not a web page (data:")
            && ok.requests().len() == 1,
        &(data, ok.requests().len()),
    );
}

#[test]
fn test_a_slow_site_ends_within_its_time() {
    let mut c = checks();
    // (a server that sent a byte every 19 s kept a list's loading busy for days: each wait was under the timeout)
    let slow = Server::start(|_| Reply::Drip(Duration::from_millis(20)));
    let limits = Limits { total: Duration::from_millis(300), ..Limits::default() };
    let started = Instant::now();
    let words = said(online().get(&slow.url("/"), &limits));
    let took = started.elapsed();
    c.check(
        "downloads: a file that comes too slowly ends with an error after the total time",
        words == "the site took over 0.3 s to send the file" && took < testkit::seconds(2.0),
        &(words, took),
    );
}

#[test]
fn a_server_that_stops_answering_ends_after_one_wait() {
    let mut c = checks();
    // (BE-DL-03: each wait for the server is 20 s in the app, 0.3 s here. A server that says nothing, or stops in the
    // middle of a file, ends the fetch after one wait, with urllib's words: its read's timeout reached the app as it
    // was)
    let server = Server::start(|path| match path {
        "/silent" => Reply::Silent,
        _ => Reply::Stops { length: 1000, sent: b"half".to_vec() },
    });
    let wait = Duration::from_millis(300);
    let limits = Limits { wait, ..Limits::default() };
    let net = online();
    // (both at once: the test takes one wait)
    let seen: Vec<(&str, String, Duration)> = std::thread::scope(|scope| {
        let fetches: Vec<_> = ["/silent", "/stops"]
            .into_iter()
            .map(|path| {
                let (net, url) = (net.clone(), server.url(path));
                scope.spawn(move || {
                    let started = Instant::now();
                    let words = said(net.get(&url, &limits));
                    (path, words, started.elapsed())
                })
            })
            .collect();
        fetches.into_iter().map(|f| f.join().unwrap()).collect()
    });
    c.check(
        "web: a server that stops answering, before its answer or in the middle of a file, ends the fetch after one \
         wait (20 s in the app), with urllib's words",
        Limits::default().wait == Duration::from_secs(20)
            && seen.iter().all(|(_, words, took)| {
                words == "timed out" && *took >= wait.mul_f64(0.8) && *took < testkit::seconds(2.0)
            }),
        &seen,
    );
}

#[test]
fn test_too_large_file_names_the_limit() {
    let mut c = checks();
    let endless = Server::start(|_| Reply::Endless);
    let net = online();
    let mut said_for = Vec::new();
    for size in [20_000_000, 3_000_000] {
        said_for.push((size, said(net.get(&endless.url("/big"), &Limits { size, ..Limits::default() }))));
    }
    c.check(
        "databases: a file past the size limit is refused with the limit in MB",
        said_for
            == [
                (20_000_000, "file is too large (over 20 MB)".to_owned()),
                (3_000_000, "file is too large (over 3 MB)".to_owned()),
            ],
        &said_for,
    );
}

#[test]
fn the_app_names_itself_and_http_errors_are_told_apart() {
    let mut c = checks();
    let server = Server::start(|path| match path {
        "/401" => Reply::status(401),
        "/403" => Reply::status(403),
        "/404" => Reply::status(404),
        _ => Reply::ok("text"),
    });
    let net = online();
    let page = net.get(&server.url("/page"), &Limits::default());
    let head = server.requests().first().map(|r| r.head.clone()).unwrap_or_default();
    c.check(
        "web: each request names the app (User-Agent \"AutoEQ-Studio/<version> (personal EQ tool)\")",
        page.as_ref().is_ok_and(|p| p.text == "text")
            && head.to_lowercase().contains("user-agent: autoeq-studio/2.0.0 (personal eq tool)\r\n"),
        &head,
    );
    let errors: Vec<(Option<u16>, String)> = ["/401", "/403", "/404"]
        .iter()
        .map(|p| match net.get(&server.url(p), &Limits::default()) {
            Ok(_) => (None, "fetched".to_owned()),
            Err(e) => (e.status(), e.words),
        })
        .collect();
    c.check(
        "web: an answer that is no page keeps its HTTP status (401 and 403 refuse, 404 is missing), in 1.7.17's words",
        errors
            == [
                (Some(401), "HTTP Error 401: Unauthorized".to_owned()),
                (Some(403), "HTTP Error 403: Forbidden".to_owned()),
                (Some(404), "HTTP Error 404: Not Found".to_owned()),
            ],
        &errors,
    );
}

#[test]
fn redirects_are_followed_one_at_a_time() {
    let mut c = checks();
    let server = Server::start(|path| match path {
        "/moved" => Reply::redirect(301, "/data/page.html?x=1"),
        "/data/page.html?x=1" => Reply::ok("moved here"),
        "/loop" => Reply::redirect(302, "/loop"),
        p if p.starts_with("/hop") => {
            let n: u32 = p[4..].parse().unwrap_or(0);
            Reply::redirect(307, &format!("/hop{}", n + 1))
        }
        _ => Reply::status(404),
    });
    let net = online();
    let moved = net.get(&server.url("/moved"), &Limits::default());
    c.check(
        "web: a moved page is followed to its new address, read relative to the old one, and the page says where it \
         came from",
        moved.as_ref().is_ok_and(|p| p.text == "moved here" && p.url == server.url("/data/page.html?x=1")),
        &moved,
    );
    let looping = said(net.get(&server.url("/loop"), &Limits::default()));
    let hops = said(net.get(&server.url("/hop0"), &Limits::default()));
    let asked_hops = server.requests().iter().filter(|r| r.path.starts_with("/hop")).count();
    c.check(
        "web: a redirect loop ends after the same address 4 times, and a chain after 10 redirects, as urllib ended them",
        looping.starts_with("HTTP Error 302: The HTTP server returned a redirect error that would lead to an infinite loop.")
            && hops.starts_with("HTTP Error 307: ")
            && asked_hops == 11,
        &(looping, hops, asked_hops),
    );
}

#[test]
fn offline_nothing_connects() {
    let mut c = checks();
    let server = Server::start(|_| Reply::ok("page"));
    let net = Net::new("2.0.0");
    let was_offline = net.offline();
    let words = said(net.get(&server.url("/"), &Limits::default()));
    c.check(
        "web: offline (as every test starts), a fetch is refused with the offline words before any connection",
        was_offline && words == net::OFFLINE && server.requests().is_empty(),
        &(was_offline, words, server.requests()),
    );
    let lan = said(online().get("http://192.168.1.1/", &Limits::default()));
    let direct = said(Web::new().get_checked("http://192.168.1.1/"));
    // (each refusal is this test's to say at its end: taken here, where they are expected)
    let refused: Vec<String> = base::guard::take_blocked(&this_test()).into_iter().map(|b| b.what).collect();
    c.check(
        "web: while the tests' guard is on, a host that isn't this PC is refused before anything is opened",
        lan == "test guard: a connection to a host outside this PC (192.168.1.1)"
            && direct == lan
            && refused == ["a connection to a host outside this PC (192.168.1.1)"; 2],
        &(lan, direct, refused),
    );
}

fn this_test() -> String {
    std::thread::current().name().unwrap_or_default().to_owned()
}

#[test]
fn a_refused_connection_fails_its_test() {
    let mut outer = checks();
    // (the inner test: its own checks, a fetch whose refusal the code it runs swallows, as the app's code may)
    let said = {
        let mut inner = checks();
        let _ = online().get("http://192.0.2.1/x", &Limits::default());
        inner.check("inner: the test itself goes on", true, &"");
        inner.finish()
    };
    let text = said.as_ref().err().cloned().unwrap_or_default();
    outer.check(
        "web: a connection the tests' guard refuses is recorded as a refused write is: the test that tried fails at its \
         end, naming it, even when the code it ran swallowed the error",
        text.contains("The test guard blocked what a test must never do")
            && text.contains(&format!("{}: a connection to a host outside this PC (192.0.2.1)", this_test())),
        &said,
    );
}

#[test]
fn no_proxy_while_the_tests_guard_is_on() {
    let mut c = checks();
    // (a proxy is a host other than this PC: while the guard is on the client takes none, whatever the variables and
    // Windows' setting say. The stand-in proxy here is on this PC, so a request it got would show)
    let site = Server::start(|_| Reply::ok("the page"));
    let proxy = Server::start(|_| Reply::ok("through the proxy"));
    let at = format!("http://127.0.0.1:{}", proxy.port);
    let windows = net::WindowsProxy {
        proxy_enable: true,
        proxy_server: Some(format!("127.0.0.1:{}", proxy.port)),
        proxy_override: None,
    };
    let proxies = net::Proxies::new([("HTTP_PROXY", at.as_str()), ("HTTPS_PROXY", at.as_str())], windows.clone());
    let through = proxies.way(&site.url("/x"));
    let net = Net::with_fetcher("2.0.0", Arc::new(Web::with_proxies(proxies)));
    net.set_offline(false);
    let got = said(net.get(&site.url("/x"), &Limits::default()));
    let windows_only = Net::with_windows_proxy("2.0.0", windows);
    windows_only.set_offline(false);
    let got_too = said(windows_only.get(&site.url("/y"), &Limits::default()));
    c.check(
        "web: while the tests' guard is on, no request goes through a proxy, whatever the proxy variables and Windows' \
         setting say",
        matches!(through, Ok(net::Way::Proxy { .. }))
            && got == format!("fetched {}", site.url("/x"))
            && got_too == format!("fetched {}", site.url("/y"))
            && site.requests().len() == 2
            && proxy.requests().is_empty(),
        &(through, got, got_too, site.requests(), proxy.requests()),
    );
}

const SITE_VAR: &str = "AEQ_PROXY_TEST_SITE";
// (not a name ending in "_PROXY": urllib, and net, take such a variable for a proxy of its own)
const PROXY_VAR: &str = "AEQ_PROXY_TEST_STAND_IN";
const NO_GUARD_CHILD: &str = "through_the_proxy_with_no_guard_child";

#[test]
#[ignore = "a helper each_request_goes_through_its_proxy_when_no_guard_is_on starts in a process of its own"]
fn through_the_proxy_with_no_guard_child() {
    // (no testkit here, so no guard: as in the app as you run it. Only the addresses on this PC the test that starts
    // it gives: its site and its proxy)
    let (Ok(site), Ok(proxy)) = (std::env::var(SITE_VAR), std::env::var(PROXY_VAR)) else { return };
    let windows = |bypass: Option<&str>| net::WindowsProxy {
        proxy_enable: true,
        proxy_server: Some(proxy.clone()),
        proxy_override: bypass.map(str::to_owned),
    };
    let through = Net::with_windows_proxy("2.0.0", windows(None));
    let past = Net::with_windows_proxy("2.0.0", windows(Some("<local>;127.0.0.*")));
    // (an https address through a proxy whose address starts https://)
    let tls_proxy = Net::with_windows_proxy(
        "2.0.0",
        net::WindowsProxy {
            proxy_enable: true,
            proxy_server: Some(format!("https=https://{proxy}")),
            proxy_override: None,
        },
    );
    println!();
    for (net, url) in [
        (&through, format!("http://{site}/x")),
        (&through, format!("https://{site}/y")),
        (&past, format!("http://{site}/z")),
        (&tls_proxy, format!("https://{site}/w")),
    ] {
        net.set_offline(false);
        println!("got {}", said(net.get(&url, &Limits::default())));
    }
}

#[test]
fn each_request_goes_through_its_proxy_when_no_guard_is_on() {
    let mut c = checks();
    // (no test may go through a proxy while the guard is on: this one starts a process with no guard, which fetches
    // from this PC's site through a stand-in proxy on this PC, which refuses. An http address and an https one go
    // through it, with CONNECT and the login; one in ProxyOverride goes straight to the site; an https one through the
    // proxy named "https://…" goes with a plain CONNECT too)
    let site = Server::start(|_| Reply::ok("the page"));
    let proxy = Server::start(|_| Reply::status(407));
    let out = helper(NO_GUARD_CHILD)
        .env(SITE_VAR, format!("127.0.0.1:{}", site.port))
        .env(PROXY_VAR, format!("u:p%40ss@127.0.0.1:{}", proxy.port))
        .env_remove(base::guard::TEST_ROOTS_VAR)
        .output()
        .unwrap();
    let got: Vec<String> =
        String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("got ")).map(str::to_owned).collect();
    let target = format!("CONNECT 127.0.0.1:{} HTTP/1.1\r\n", site.port);
    // (u:p@ss, as Basic sends it)
    let login = "proxy-authorization: basic dtpwqhnz\r\n";
    let asked = proxy.requests();
    let refused = "got <urlopen error Tunnel connection failed: 407 Proxy Authentication Required>";
    let connect = |r: &server::Request| r.head.starts_with(&target) && r.head.to_lowercase().contains(login);
    c.check(
        "web: with no guard, each request goes through the proxy urllib took for it (CONNECT and the login; a refusal in \
         urllib's words), and one the proxy's list of exceptions names goes straight to the site",
        out.status.success()
            && got.len() == 4
            && got[..3]
                == [
                    "got HTTP Error 407: Proxy Authentication Required".to_owned(),
                    refused.to_owned(),
                    format!("got fetched http://127.0.0.1:{}/z", site.port),
                ]
            && asked.len() == 3
            && asked[..2].iter().all(connect)
            && site.requests().iter().map(|r| r.path.as_str()).collect::<Vec<_>>() == ["/z"],
        &(out.status, &got, &asked, site.requests(), String::from_utf8_lossy(&out.stderr)),
    );
    c.check(
        "web: with no guard, an https address through a proxy whose address starts https:// asks it with a plain \
         CONNECT, as urllib did, TLS going to the site only",
        got.get(3).map(String::as_str) == Some(refused) && asked.get(2).is_some_and(connect),
        &(got.get(3), asked.get(2)),
    );
}

/// The real client's own get, as a test's helper (net::Fetch is the trait).
trait Checked {
    fn get_checked(&self, url: &str) -> Result<net::Page, net::NetError>;
}

impl Checked for Web {
    fn get_checked(&self, url: &str) -> Result<net::Page, net::NetError> {
        net::Fetch::get(self, url, &Limits::default(), &net::user_agent("2.0.0"))
    }
}

#[test]
fn a_secure_address_uses_windows_own_tls() {
    let mut c = checks();
    // (Windows' own TLS and certificate store, as 1.7.17's Python used Windows' store: the client is made with its
    // roots set, so a secure address gets as far as the handshake. A server here that closes at once fails it, in
    // urllib's form, and nothing stops the app)
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let closing = std::thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            drop(stream);
        }
    });
    let started = Instant::now();
    let words = said(online().get(&format!("https://127.0.0.1:{port}/"), &Limits::default()));
    let _ = closing.join();
    c.check(
        "web: a secure address is fetched over Windows' own TLS; a handshake that fails is that fetch's error, in \
         urllib's form",
        words.starts_with("<urlopen error ") && started.elapsed() < testkit::seconds(5.0),
        &words,
    );
}
