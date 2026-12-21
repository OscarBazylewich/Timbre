//! The proxy each request goes through, against python-final's own answers (tests/fixtures/net.json's "proxy",
//! recorded by rust/tools/record_databases_fixtures.py with the variables and winreg stood in): the proxies of the
//! environment's variables and of Windows' setting, the addresses reached without them, fnmatch's patterns, a proxy's
//! address taken apart, %XX undone, host and port, and whole requests through 1.7.17's opener, stopped where they
//! would connect. Then the variables of this process as net reads them, in a process of its own.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use base::pyjson::Value;
use net::proxy::{self, Proxies, Way, WindowsProxy};
use net::url;
use testkit::checks;

fn fx() -> &'static Value {
    testkit::fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("net.json"))
}

fn rows(name: &str) -> &'static [Value] {
    fx().get("proxy").and_then(|p| p.get(name)).and_then(Value::as_list).unwrap_or_else(|| panic!("no {name}"))
}

fn s(v: &Value) -> &str {
    v.as_str().expect("a text in the fixture")
}

fn list(v: &Value) -> &[Value] {
    v.as_list().expect("a list in the fixture")
}

/// The variables of a recorded case: [[name, value], …].
fn variables(v: &Value) -> Vec<(&str, &str)> {
    list(v).iter().map(|p| (s(&list(p)[0]), s(&list(p)[1]))).collect()
}

/// A recorded dict of proxies, [[scheme, address], …].
fn pairs(v: &Value) -> Vec<(String, String)> {
    variables(v).into_iter().map(|(a, b)| (a.to_owned(), b.to_owned())).collect()
}

/// Windows' setting of a recorded case ({value: …}, one left out missing), ProxyEnable judged as Python judged it.
fn windows(v: &Value) -> WindowsProxy {
    let text = |name: &str| v.get(name).and_then(Value::as_str).map(str::to_owned);
    WindowsProxy {
        proxy_enable: match v.get("ProxyEnable") {
            Some(Value::Int(n)) => *n != 0,
            Some(Value::Str(t)) => !t.is_empty(),
            Some(other) => panic!("a ProxyEnable of another kind: {other:?}"),
            None => false,
        },
        proxy_server: text("ProxyServer"),
        proxy_override: text("ProxyOverride"),
    }
}

/// What the app shows for a recorded error ({"raises", "words"}): the words alone, the type's name before them for
/// InvalidURL (a fault of the code to Sources, as the lists show it).
fn shown(v: &Value) -> Option<String> {
    let kind = v.get("raises")?.as_str()?;
    let words = s(v.get("words")?);
    Some(if kind == "InvalidURL" { format!("{kind}: {words}") } else { words.to_owned() })
}

#[test]
fn the_proxies_of_the_variables_and_of_windows_as_urllib_has_them() {
    let mut c = checks();
    let wrong: Vec<String> = rows("environment")
        .iter()
        .filter_map(|row| {
            let r = list(row);
            let got = proxy::environment_proxies(variables(&r[0]));
            (got != pairs(&r[1])).then(|| format!("{:?}: {got:?}, not {:?}", variables(&r[0]), pairs(&r[1])))
        })
        .collect();
    c.check(
        "proxy: the environment's proxy variables as urllib took them (names in any case, an empty one left out, \
         REQUEST_METHOD drops http's)",
        wrong.is_empty() && rows("environment").len() > 15,
        &wrong,
    );
    let wrong: Vec<String> = rows("registry")
        .iter()
        .filter_map(|row| {
            let r = list(row);
            let got = proxy::registry_proxies(&windows(&r[0]));
            (got != pairs(&r[1])).then(|| format!("{:?}: {got:?}, not {:?}", windows(&r[0]), pairs(&r[1])))
        })
        .collect();
    c.check(
        "proxy: Windows' proxy setting as urllib took it (on or off, one address for every scheme or one for each, \
         \"http://\" added, a socks proxy for http and https, a part without \"=\" ending the reading)",
        wrong.is_empty() && rows("registry").len() > 20,
        &wrong,
    );
}

#[test]
fn the_addresses_reached_without_the_proxy_as_urllib_has_them() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for row in rows("bypass environment") {
        let r = list(row);
        let environment = match r[1].as_str() {
            Some(no) => vec![("no".to_owned(), no.to_owned())],
            None => Vec::new(),
        };
        if proxy::bypass_environment(s(&r[0]), &environment) != r[2].as_bool().unwrap() {
            wrong.push(format!("NO_PROXY {:?}: {}", r[1], s(&r[0])));
        }
    }
    for row in rows("bypass registry") {
        let r = list(row);
        if proxy::bypass_registry(s(&r[0]), &windows(&r[1])) != r[2].as_bool().unwrap() {
            wrong.push(format!("Windows {:?}: {}", r[1], s(&r[0])));
        }
    }
    for row in rows("override") {
        let r = list(row);
        if proxy::bypass_override(s(&r[0]), s(&r[1])) != r[2].as_bool().unwrap() {
            wrong.push(format!("ProxyOverride {:?}: {:?}", s(&r[1]), s(&r[0])));
        }
    }
    c.check(
        "proxy: the addresses reached without the proxy as urllib chose them (NO_PROXY's names and \"*\", Windows' \
         ProxyOverride with \"<local>\" and wildcards, while the proxy is on)",
        wrong.is_empty(),
        &wrong,
    );
    let wrong: Vec<String> = rows("fnmatch")
        .iter()
        .filter_map(|row| {
            let r = list(row);
            let got = proxy::fnmatch(s(&r[0]), s(&r[1]));
            (got != r[2].as_bool().unwrap()).then(|| format!("{:?} against {:?}: {got}", s(&r[0]), s(&r[1])))
        })
        .collect();
    c.check(
        "proxy: a name against a wildcard pattern as fnmatch matched it on Windows (case and slashes alike, \"*\", \
         \"?\", sets, ranges and their odd forms)",
        wrong.is_empty() && rows("fnmatch").len() > 40,
        &wrong,
    );
}

#[test]
fn a_proxy_s_address_taken_apart_as_urllib_has_it() {
    let mut c = checks();
    let opt = |v: Option<&str>| v.map_or(Value::Null, Value::from);
    let mut wrong = Vec::new();
    for row in rows("parse") {
        let r = list(row);
        let got = proxy::parse_proxy(s(&r[0])).map(|p| {
            Value::List(vec![
                opt(p.scheme.as_deref()),
                opt(p.user.as_deref()),
                opt(p.password.as_deref()),
                Value::from(p.host_port.as_str()),
            ])
        });
        let want = shown(&r[1]).map_or_else(|| Ok(r[1].clone()), Err);
        if got != want {
            wrong.push(format!("{:?}: {got:?}, not {want:?}", s(&r[0])));
        }
    }
    for row in rows("unquote") {
        let r = list(row);
        if url::unquote(s(&r[0])) != s(&r[1]) {
            wrong.push(format!("unquote {:?}: {:?}", s(&r[0]), url::unquote(s(&r[0]))));
        }
    }
    for row in rows("host port") {
        let r = list(row);
        let got = proxy::host_port(s(&r[0]), r[1].as_i64().unwrap()).map(|(host, port)| {
            Value::List(vec![
                Value::from(host.as_str()),
                Value::Int(port),
                Value::Int(i64::from(proxy::connect_port(port))),
            ])
        });
        let want = shown(&r[2]).map_or_else(|| Ok(r[2].clone()), Err);
        if got != want {
            wrong.push(format!("host and port of {:?}: {got:?}, not {want:?}", s(&r[0])));
        }
    }
    c.check(
        "proxy: a proxy's address taken apart as urllib took it (scheme, user, password, host and port, %XX undone), \
         and its port as Windows connects to it",
        wrong.is_empty(),
        &wrong,
    );
}

/// A way in the recording's form: {"direct": true}, or the connection {"tls", "host", "connect", "tunnel", "auth"}
/// ("tls": TLS on the connection, to the site through CONNECT or to the proxy itself).
fn recorded(way: &Way) -> Value {
    match way {
        Way::Direct => base::pyjson::loads(r#"{"direct": true}"#).unwrap(),
        Way::Proxy { host, port, tls, tunnel, login } => {
            let mut d = base::pyjson::Dict::new();
            d.insert("tls".into(), Value::Bool(*tls || tunnel.is_some()));
            d.insert("host".into(), Value::from(host.as_str()));
            d.insert("connect".into(), Value::Int(i64::from(*port)));
            d.insert(
                "tunnel".into(),
                tunnel
                    .as_ref()
                    .map_or(Value::Null, |(h, p)| Value::List(vec![Value::from(h.as_str()), Value::Int(*p)])),
            );
            d.insert("auth".into(), login.as_ref().map_or(Value::Null, |(u, p)| Value::from(format!("{u}:{p}"))));
            Value::Dict(d)
        }
    }
}

#[test]
fn each_address_goes_where_1_7_17_sent_it() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for row in rows("routes") {
        let r = list(row);
        let proxies = Proxies::new(variables(&r[0]), windows(&r[1]));
        let got = proxies.way(s(&r[2])).map(|w| recorded(&w));
        let want = match shown(&r[3]) {
            Some(words) => Err(words),
            None => {
                // (the recording also has the port as Python read it: the way keeps the port Windows connects to)
                let mut d = r[3].as_dict().unwrap().clone();
                d.shift_remove("port");
                Ok(Value::Dict(d))
            }
        };
        if got != want {
            wrong.push(format!("{} with {:?} and {:?}: {got:?}, not {want:?}", s(&r[2]), variables(&r[0]), r[1]));
        }
    }
    c.check(
        "proxy: each address goes where 1.7.17's opener sent it: straight, through the proxy (CONNECT for https, TLS to \
         an https:// proxy for http, the user and password sent), or refused with urllib's words",
        wrong.is_empty() && rows("routes").len() > 45,
        &wrong,
    );
}

const CHILD: &str = "the_proxies_of_this_process_child";

/// The variables a test gives the process it starts (Windows' own lookup ignores their case).
const GIVEN: &[(&str, &str)] = &[("https_proxy", "http://u:p%40ss@proxy.test:3128"), ("No_Proxy", "b.example")];

#[test]
#[ignore = "a helper the_proxies_of_this_process starts in a process of its own, with variables it gives it"]
fn the_proxies_of_this_process_child() {
    let proxies = Proxies::of_this_process(WindowsProxy::default());
    // (on a line of its own: the test runner's "test … " line is still open)
    println!();
    for address in ["https://a.test/x", "https://b.example/", "http://a.test/"] {
        println!("way {:?}", proxies.way(address));
    }
}

#[test]
fn the_proxies_of_this_process() {
    let mut c = checks();
    // (no test may change its own process's variables: the helper runs in a process of its own, which gets only the
    // proxy variables this test gives it)
    let mut child = Command::new(std::env::current_exe().unwrap());
    child.args([CHILD, "--exact", "--ignored", "--nocapture", "--test-threads=1"]);
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "ALL_PROXY", "FTP_PROXY", "SOCKS_PROXY", "REQUEST_METHOD"] {
        child.env_remove(name);
    }
    for (name, value) in GIVEN {
        child.env(name, value);
    }
    let out = child
        .env_remove("AUTOEQSTUDIO_CHECK_LOG")
        .env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER")
        .creation_flags(0x0800_0000) // (CREATE_NO_WINDOW)
        .output()
        .unwrap();
    let said: Vec<String> =
        String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("way ")).map(str::to_owned).collect();
    let through = Way::Proxy {
        host: "proxy.test".into(),
        port: 3128,
        tls: false,
        tunnel: Some(("a.test".into(), 443)),
        login: Some(("u".into(), "p@ss".into())),
    };
    let want: Vec<String> = [Ok(through), Ok(Way::Direct), Ok(Way::Direct)]
        .iter()
        .map(|w: &Result<Way, String>| format!("way {w:?}"))
        .collect();
    c.check(
        "proxy: net reads this process's proxy variables itself, their names in any case (Windows' setting comes from \
         its caller)",
        out.status.success() && said == want,
        &(out.status, said, String::from_utf8_lossy(&out.stderr)),
    );
}
