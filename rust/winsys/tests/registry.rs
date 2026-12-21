//! The registry wrapper: values as 1.7.17's winreg gave them (each kind and its edge cases), what Python made of them
//! (str() and truth: the fixture's "py_values"), the in-memory stand-in, and the real registry: read only, its writes
//! refused while the tests' guard is on, before Windows is asked.

mod common;

use base::pyjson::Value as J;
use common::*;
use testkit::checks;
use winsys::proxy::{INTERNET_SETTINGS, windows_proxy};
use winsys::registry::{
    Hive, REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_NONE, REG_QWORD, REG_SZ, Registry, StandIn, Value,
    Windows, bytes_repr, sz_bytes, words,
};

fn utf16(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

#[test]
fn values_as_winreg_gave_them() {
    let mut c = checks();
    let cases: Vec<(u32, Vec<u8>, Value)> = vec![
        (REG_SZ, sz_bytes("Speakers"), Value::Text("Speakers".into())),
        (REG_SZ, utf16(&[0x41, 0, 0x42, 0]), Value::Text("A".into())),
        (REG_SZ, utf16(&[0x41, 0x42]), Value::Text("AB".into())),
        (REG_SZ, Vec::new(), Value::Text(String::new())),
        (REG_EXPAND_SZ, sz_bytes("%ProgramFiles%\\x"), Value::Text("%ProgramFiles%\\x".into())),
        (REG_DWORD, 8u32.to_le_bytes().to_vec(), Value::Int(8)),
        (REG_DWORD, Vec::new(), Value::Int(0)),
        (REG_QWORD, (1u64 << 40).to_le_bytes().to_vec(), Value::Int(1 << 40)),
        (REG_MULTI_SZ, utf16(&[0x61, 0, 0x62, 0, 0]), Value::List(vec!["a".into(), "b".into()])),
        (REG_MULTI_SZ, utf16(&[0x61, 0, 0, 0x62, 0, 0]), Value::List(vec!["a".into(), "".into(), "b".into()])),
        (REG_MULTI_SZ, utf16(&[0x61, 0, 0, 0]), Value::List(vec!["a".into(), "".into()])),
        (REG_MULTI_SZ, utf16(&[0, 0]), Value::List(vec!["".into()])),
        (REG_MULTI_SZ, utf16(&[0x61]), Value::List(vec!["a".into()])),
        (REG_MULTI_SZ, Vec::new(), Value::List(Vec::new())),
        (REG_BINARY, vec![1, 2], Value::Bytes(vec![1, 2])),
        (REG_BINARY, Vec::new(), Value::Nothing),
        (REG_NONE, vec![7], Value::Bytes(vec![7])),
        (5, vec![0, 0, 0, 1], Value::Bytes(vec![0, 0, 0, 1])),
    ];
    let wrong: Vec<_> =
        cases.iter().filter(|(k, d, want)| Value::from_raw(*k, d) != *want).map(|(k, d, w)| (k, d, w)).collect();
    c.check(
        "registry: each kind of value as Python's winreg gave it (a text up to its first NUL, numbers, lists of texts \
         as winreg split them, bytes, None for an empty value of another kind)",
        wrong.is_empty(),
        &wrong,
    );
}

/// A fixture value as the registry value Python had.
fn value_of(v: &J) -> Value {
    let kind = text(v.get("kind").unwrap());
    let raw = v.get("value").unwrap();
    match kind {
        "str" => Value::Text(text(raw).to_owned()),
        "int" => Value::Int(text(raw).parse().expect("a number")),
        "bytes" => {
            let hex = text(raw);
            Value::Bytes((0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect())
        }
        "list" => Value::List(list(raw).iter().map(|s| text(s).to_owned()).collect()),
        _ => Value::Nothing,
    }
}

#[test]
fn str_and_truth_as_python_had_them() {
    let mut c = checks();
    let wrong: Vec<_> = list(part("py_values"))
        .iter()
        .filter_map(|v| {
            let value = value_of(v);
            // (Python's empty bytes are winreg's None for a value without data: both are false; str() differs)
            let (s, t) = (value.py_str(), value.truthy());
            let want = (text(v.get("str").unwrap()).to_owned(), v.get("truth").and_then(J::as_bool).unwrap());
            (want != (s.clone(), t)).then_some((value, s, t, want))
        })
        .collect();
    c.check(
        "registry: str() and truth of each kind of value as Python gave them (texts, numbers, bytes, lists, None)",
        wrong.is_empty() && bytes_repr(b"\"'") == "b'\"\\''",
        &wrong,
    );
}

#[test]
fn the_stand_in_registry() {
    let mut c = checks();
    let r = StandIn::new();
    r.put_text(Hive::LocalMachine, r"SOFTWARE\EqualizerAPO", "InstallPath", r"C:\APO");
    r.make_key(Hive::LocalMachine, r"SOFTWARE\EqualizerAPO\Child APOs\{B}");
    r.make_key(Hive::LocalMachine, r"SOFTWARE\EqualizerAPO\Child APOs\{a}");
    r.make_key(Hive::CurrentUser, r"Software\Microsoft\Windows\CurrentVersion\Run");
    let read = (
        r.value(Hive::LocalMachine, r"software\equalizerapo", "installpath"),
        r.subkeys(Hive::LocalMachine, r"SOFTWARE\EqualizerAPO\Child APOs"),
        r.subkeys(Hive::LocalMachine, r"SOFTWARE\Nothing"),
        r.has_key(Hive::LocalMachine, r"SOFTWARE\EqualizerAPO"),
        r.value(Hive::CurrentUser, r"SOFTWARE\EqualizerAPO", "InstallPath"),
    );
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let wrote = (
        r.set_text(Hive::CurrentUser, run, "AutoEQ Studio", "x").is_ok(),
        r.set_text(Hive::CurrentUser, r"Software\Nowhere", "a", "x").map_err(|e| e.raw_os_error()),
        r.delete_value(Hive::CurrentUser, run, "Not there").is_ok(),
        r.delete_value(Hive::CurrentUser, run, "AutoEQ Studio").is_ok(),
        r.value(Hive::CurrentUser, run, "AutoEQ Studio"),
    );
    r.fail_writes(Some(5));
    let denied = r.set_text(Hive::CurrentUser, run, "AutoEQ Studio", "x").map_err(|e| words(&e));
    c.check(
        "registry: the stand-in reads keys and value names in any case, lists subkeys A to Z, writes only into keys \
         that are there, notes each write, and can refuse them as Windows does",
        read == (Some(Value::Text(r"C:\APO".into())), Some(vec!["{a}".to_owned(), "{B}".to_owned()]), None, true, None)
            && wrote == (true, Err(Some(2)), true, true, None)
            && denied == Err("[WinError 5] Access is denied".to_owned())
            && r.writes()
                == [
                    format!(r"set HKCU\{run}: AutoEQ Studio = x"),
                    format!(r"delete HKCU\{run}: Not there"),
                    format!(r"delete HKCU\{run}: AutoEQ Studio"),
                ],
        &(read, wrote, denied, r.writes()),
    );
}

#[test]
fn the_real_registry_is_read_and_never_written_by_a_test() {
    let mut c = checks();
    let run = r"Software\Microsoft\Windows\CurrentVersion\Run";
    // (the writes are refused before Windows is asked: the value named is one no program uses)
    let set = Windows.set_text(Hive::CurrentUser, run, "AutoEQ Studio winsys test (never written)", "x");
    let delete = Windows.delete_value(Hive::CurrentUser, run, "AutoEQ Studio winsys test (never written)");
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    let reads = (
        Windows.has_key(Hive::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion"),
        Windows.value(Hive::LocalMachine, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber"),
        Windows.subkeys(Hive::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion").map(|k| !k.is_empty()),
        Windows.value(Hive::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion", "No such value"),
        Windows.has_key(Hive::LocalMachine, r"SOFTWARE\No such key (winsys test)"),
    );
    c.check(
        "registry: while the tests' guard is on, a write to the real registry is refused and recorded before Windows \
         is asked; reads work",
        set.as_ref().is_err_and(|e| e.to_string().starts_with("test guard: a registry write (HKCU\\"))
            && delete.is_err()
            && blocked.len() == 2
            && reads.0
            && reads.1.as_ref().and_then(|v| v.text()).is_some_and(|b| b.parse::<u32>().is_ok())
            && reads.2 == Some(true)
            && reads.3.is_none()
            && !reads.4,
        &(set, delete, blocked, reads),
    );
}

#[test]
fn windows_proxy_setting_as_urllib_read_it() {
    let mut c = checks();
    let none = windows_proxy(&StandIn::new());
    let r = StandIn::new();
    r.put_dword(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyEnable", 1);
    r.put_text(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyServer", "http=proxy:8080;https=proxy:8443");
    r.put_text(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyOverride", "<local>;*.example.com");
    let on = windows_proxy(&r);
    let odd = StandIn::new();
    odd.put(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyEnable", REG_BINARY, &[0]);
    odd.put_dword(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyServer", 5);
    let odd = windows_proxy(&odd);
    let off = StandIn::new();
    off.put_dword(Hive::CurrentUser, INTERNET_SETTINGS, "ProxyEnable", 0);
    let off = windows_proxy(&off);
    c.check(
        "proxy: Windows' proxy setting read for net as urllib read it: on when ProxyEnable is true in Python's eyes \
         (a byte 0 is), each text as str() of its value, None when missing",
        none == net::WindowsProxy::default()
            && on.proxy_enable
            && on.proxy_server.as_deref() == Some("http=proxy:8080;https=proxy:8443")
            && on.proxy_override.as_deref() == Some("<local>;*.example.com")
            && odd.proxy_enable
            && odd.proxy_server.as_deref() == Some("5")
            && !off.proxy_enable,
        &(none, on, odd, off),
    );
}
