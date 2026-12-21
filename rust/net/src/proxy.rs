//! The proxy each request goes through, as 1.7.17's urllib chose it (ProxyHandler, Python 3.14.7 on Windows), so the
//! app reaches the internet wherever 1.7.17 did, at home and behind a company's proxy:
//!
//! - the environment's proxy variables first (getproxies_environment: each <name>_PROXY, HTTP_PROXY, HTTPS_PROXY,
//!   ALL_PROXY, NO_PROXY, a tool's own …, in any case, as Windows keeps names; an empty one left out; REQUEST_METHOD set
//!   drops http's), else Windows' proxy setting
//!   (getproxies_registry: ProxyEnable and ProxyServer, "host:port" for every scheme or "http=…;https=…" per scheme,
//!   "http://" put before an address without a scheme);
//! - the addresses reached without it: NO_PROXY's names when any proxy variable is set (proxy_bypass_environment),
//!   else ProxyOverride's ("<local>" for a name without a dot, and wildcards: _proxy_bypass_winreg_override);
//! - an https address through the proxy's CONNECT, TLS to the site; an http address sent to the proxy whole, over TLS
//!   for an "https://" proxy; a proxy of another kind for an http address refused with urllib's words.
//!
//! net reads the variables itself; Windows' setting comes from its caller (winsys reads the registry: net never
//! does). Each function here is the urllib (or http.client, fnmatch) function it names, checked against python-final's
//! answers recorded in tests\fixtures\net.json.

use crate::url;

/// Windows' proxy setting for this user (HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings), as
/// winsys reads it. Missing values are as `default()` has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowsProxy {
    /// ProxyEnable as Python judged it: on when its value is a number other than 0, or a text or bytes that isn't
    /// empty; off when it is missing.
    pub proxy_enable: bool,
    /// ProxyServer as text (None: missing).
    pub proxy_server: Option<String>,
    /// ProxyOverride as text: the addresses reached without the proxy, ";" between them (None: missing).
    pub proxy_override: Option<String>,
}

/// What urllib took from a proxy's address (_parse_proxy): its scheme in lower case (None for an address without
/// one: the request's own is used), the user and password before its "@", and its "host:port".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyAddress {
    pub scheme: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub host_port: String,
}

/// How 1.7.17's opener sent a request for an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    /// Straight to the site.
    Direct,
    /// Through the proxy at `host` and `port` (the port as Windows connects to it), with this user and password. An
    /// https address goes through the proxy's CONNECT to `tunnel` (the site's host and port), TLS to the site; an
    /// http address is sent to the proxy whole, over TLS to the proxy when `tls` (a proxy whose address starts
    /// "https://").
    Proxy { host: String, port: u16, tls: bool, tunnel: Option<(String, i64)>, login: Option<(String, String)> },
}

/// The proxies of this app: urllib's from the environment's variables, else Windows' setting, both as they were when
/// it was made (1.7.17 read ProxyOverride again at each request: a change made while the app runs counts here from its
/// next start).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proxies {
    environment: Vec<(String, String)>,
    windows: WindowsProxy,
}

impl Proxies {
    /// The proxies of these environment variables (name, value) and this Windows setting.
    pub fn new<'a>(variables: impl IntoIterator<Item = (&'a str, &'a str)>, windows: WindowsProxy) -> Proxies {
        Proxies { environment: environment_proxies(variables), windows }
    }

    /// The proxies of this process's variables, read once (Python read them once, as it started), and this Windows
    /// setting. Every variable urllib took is read: each <name>_PROXY in any case (ALL_PROXY, NO_PROXY, a tool's own
    /// such as NPM_CONFIG_PROXY), and REQUEST_METHOD; no other is kept.
    pub fn of_this_process(windows: WindowsProxy) -> Proxies {
        let variables: Vec<(String, String)> = std::env::vars_os()
            .map(|(name, value)| (name.to_string_lossy().into_owned(), value.to_string_lossy().into_owned()))
            .filter(|(name, _)| {
                let name = base::words::upper(name);
                name == "REQUEST_METHOD" || proxy_scheme(&name).is_some()
            })
            .collect();
        Proxies::new(variables.iter().map(|(name, value)| (name.as_str(), value.as_str())), windows)
    }

    /// getproxies(): {scheme: proxy address}, the environment's when it names any, else Windows' setting's.
    pub fn by_scheme(&self) -> Vec<(String, String)> {
        if self.environment.is_empty() { registry_proxies(&self.windows) } else { self.environment.clone() }
    }

    /// proxy_bypass(host): whether a request for this host (an address's "host:port") goes without the proxy.
    pub fn bypass(&self, host: &str) -> bool {
        if self.environment.is_empty() {
            bypass_registry(host, &self.windows)
        } else {
            bypass_environment(host, &self.environment)
        }
    }

    /// How a request for this address goes, as ProxyHandler and the HTTP handlers of 1.7.17's opener sent it; Err:
    /// the words of urllib's refusal (nothing was sent).
    pub fn way(&self, address: &str) -> Result<Way, String> {
        let (Some(scheme), rest) = split_type(address) else { return Ok(Way::Direct) };
        let host = split_host(rest).map(url::unquote).unwrap_or_default();
        // (ProxyHandler makes a handler of each scheme in lower case: of two that are alike, the last)
        let Some(proxy) =
            self.by_scheme().into_iter().filter(|(s, _)| base::words::lower(s) == scheme).map(|(_, p)| p).next_back()
        else {
            return Ok(Way::Direct);
        };
        let parts = parse_proxy(&proxy)?;
        let kind = parts.scheme.clone().unwrap_or_else(|| scheme.clone());
        if !host.is_empty() && self.bypass(&host) {
            return Ok(Way::Direct);
        }
        let login = match (&parts.user, &parts.password) {
            (Some(user), Some(password)) if !user.is_empty() && !password.is_empty() => {
                Some((url::unquote(user), url::unquote(password)))
            }
            _ => None,
        };
        let https = scheme == "https";
        // (an http address through a proxy of another kind started over as that kind: 1.7.17's opener knew only http
        // and https. Through an "https://" proxy it went over TLS to that proxy; when an https proxy was set too,
        // urllib went to the first through the other's CONNECT, which is not copied here)
        if !https && kind != "http" && kind != "https" {
            return Err(format!("<urlopen error unknown url type: {kind}>"));
        }
        let tls = !https && kind == "https";
        let proxy_host = url::unquote(&parts.host_port);
        if proxy_host.is_empty() {
            return Err("<urlopen error no host given>".to_owned());
        }
        let (proxy_host, port) = host_port(&proxy_host, if https || tls { 443 } else { 80 })?;
        host_characters(&proxy_host)?;
        let tunnel = if https { Some(host_port(&host, 443)?) } else { None };
        Ok(Way::Proxy { host: proxy_host, port: connect_port(port), tls, tunnel, login })
    }
}

/// `value` under `key` in an ordered dict of Python's: a key met before keeps its place.
fn put(dict: &mut Vec<(String, String)>, key: &str, value: String) {
    match dict.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => dict.push((key.to_owned(), value)),
    }
}

fn get<'a>(dict: &'a [(String, String)], key: &str) -> Option<&'a str> {
    dict.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// getproxies_environment as Python reads Windows' variables: {scheme: proxy address} of each variable named
/// <scheme>_PROXY whose value isn't empty, the scheme in lower case; REQUEST_METHOD set (a program a web server runs,
/// where a page's "Proxy:" header could set HTTP_PROXY) drops http's.
pub fn environment_proxies<'a>(variables: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<(String, String)> {
    // (os.environ keeps Windows' names in upper case: a name met twice keeps its first place and its last value. So
    // urllib's second pass, for names in lower case, finds none)
    let mut environ: Vec<(String, String)> = Vec::new();
    for (name, value) in variables {
        put(&mut environ, &base::words::upper(name), value.to_owned());
    }
    let mut proxies = Vec::new();
    for (name, value) in &environ {
        if let Some(scheme) = proxy_scheme(name).filter(|_| !value.is_empty()) {
            put(&mut proxies, &scheme, value.clone());
        }
    }
    if environ.iter().any(|(name, _)| name == "REQUEST_METHOD") {
        proxies.retain(|(scheme, _)| scheme != "http");
    }
    proxies
}

/// The scheme a variable named <scheme>_PROXY (its name as os.environ keeps it, in upper case) gives, in lower case;
/// None for any other name.
fn proxy_scheme(name: &str) -> Option<String> {
    let chars: Vec<char> = name.chars().collect();
    let n = chars.len();
    (n > 5 && chars[n - 6] == '_' && base::words::lower(&chars[n - 5..].iter().collect::<String>()) == "proxy")
        .then(|| base::words::lower(&chars[..n - 6].iter().collect::<String>()))
}

/// getproxies_registry: {scheme: proxy address} of Windows' setting while it is on. "host:port" alone serves http,
/// https and ftp; a part of "http=…;https=…" without "=" ends the reading (urllib's ValueError, the parts before it
/// kept); an address without a scheme gets "http://" (for http, https and ftp) or "socks://"; a socks proxy serves
/// http and https too when they have none, as SOCKS4.
pub fn registry_proxies(windows: &WindowsProxy) -> Vec<(String, String)> {
    let mut proxies = Vec::new();
    let Some(server) = windows.proxy_server.as_deref().filter(|_| windows.proxy_enable) else { return proxies };
    let server = if !server.contains('=') && !server.contains(';') {
        format!("http={server};https={server};ftp={server}")
    } else {
        server.to_owned()
    };
    for part in server.split(';') {
        let Some((protocol, address)) = part.split_once('=') else { return proxies };
        let address = if has_scheme(address) {
            address.to_owned()
        } else if matches!(protocol, "http" | "https" | "ftp") {
            format!("http://{address}")
        } else if protocol == "socks" {
            format!("socks://{address}")
        } else {
            address.to_owned()
        };
        put(&mut proxies, protocol, address);
    }
    if let Some(socks) = get(&proxies, "socks").filter(|s| !s.is_empty()) {
        let address =
            socks.strip_prefix("socks://").map_or_else(|| socks.to_owned(), |rest| format!("socks4://{rest}"));
        for scheme in ["http", "https"] {
            if get(&proxies, scheme).is_none_or(str::is_empty) {
                put(&mut proxies, scheme, address.clone());
            }
        }
    }
    proxies
}

/// re.match('(?:[^/:]+)://', address): a scheme and "://" at the start.
fn has_scheme(address: &str) -> bool {
    match address.find(['/', ':']) {
        Some(i) if i > 0 => address[i..].starts_with("://"),
        _ => false,
    }
}

/// urllib's _splitport: "host:port" taken apart at its last ":" when only the digits 0 to 9 follow it, or none
/// ("host:" is "host" with no port).
fn split_port(host: &str) -> (&str, Option<&str>) {
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => (name, (!port.is_empty()).then_some(port)),
        _ => (host, None),
    }
}

/// proxy_bypass_environment: whether NO_PROXY's names take this host ("host:port") past the proxy: "*" all of
/// them; else a name (its leading dots taken off) that is the host, with or without its port, or ends it after a dot;
/// case ignored.
pub fn bypass_environment(host: &str, environment: &[(String, String)]) -> bool {
    let Some(no_proxy) = get(environment, "no") else { return false };
    if no_proxy == "*" {
        return true;
    }
    let host = base::words::lower(host);
    let (host_only, _) = split_port(&host);
    for name in no_proxy.split(',') {
        let name = base::words::strip(name);
        if name.is_empty() {
            continue;
        }
        let name = base::words::lower(name.trim_start_matches('.'));
        if host_only == name || host == name {
            return true;
        }
        let dotted = format!(".{name}");
        if host_only.ends_with(&dotted) || host.ends_with(&dotted) {
            return true;
        }
    }
    false
}

/// proxy_bypass_registry: whether Windows' ProxyOverride takes this host past the proxy (while the proxy is on and
/// the list isn't empty).
pub fn bypass_registry(host: &str, windows: &WindowsProxy) -> bool {
    match windows.proxy_override.as_deref() {
        Some(list) if windows.proxy_enable && !list.is_empty() => bypass_override(host, list),
        _ => false,
    }
}

/// _proxy_bypass_winreg_override: whether one of the list's entries (";" between them, white space around each taken
/// off) takes this host, without its port: "<local>" a host without a dot, any other a wildcard pattern of fnmatch's.
pub fn bypass_override(host: &str, list: &str) -> bool {
    let (host, _) = split_port(host);
    list.split(';').any(|entry| {
        let entry = base::words::strip(entry);
        if entry == "<local>" { !host.contains('.') } else { fnmatch(host, entry) }
    })
}

/// One part of a pattern of fnmatch's, as fnmatch.translate makes its regular expression.
#[derive(Clone, Debug, PartialEq)]
enum Glob {
    /// "*": any run of characters, none too.
    Star,
    /// "?" (and "[!]" made of an empty range): any one character.
    One,
    Char(char),
    /// One character of these ranges (one not of them when `negated`).
    Set {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
    /// A set left empty by a range that runs backwards: nothing matches.
    Never,
}

impl Glob {
    fn takes(&self, c: char) -> bool {
        match self {
            Glob::Star | Glob::One => true,
            Glob::Char(x) => *x == c,
            Glob::Set { negated, ranges } => ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi) != *negated,
            Glob::Never => false,
        }
    }
}

/// fnmatch.fnmatch on Windows: the name and the pattern case-normalised (os.path.normcase: Windows' lower case, "/"
/// made "\"), then the whole name against the pattern: "*" any run of characters, "?" any one, "[…]" one of a set
/// ("[!…]" one not of it, "a-z" a range), anything else itself; a "[" with no "]" after it is itself.
pub fn fnmatch(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = base::words::normcase(name).chars().collect();
    let pattern: Vec<char> = base::words::normcase(pattern).chars().collect();
    let globs = globs(&pattern);
    if globs.contains(&Glob::Never) {
        return false;
    }
    // (the positions of the name each part can end at)
    let mut reach = vec![false; name.len() + 1];
    reach[0] = true;
    for g in &globs {
        let mut next = vec![false; name.len() + 1];
        if *g == Glob::Star {
            let mut on = false;
            for (at, r) in reach.iter().enumerate() {
                on |= *r;
                next[at] = on;
            }
        } else {
            for (at, &c) in name.iter().enumerate() {
                next[at + 1] = reach[at] && g.takes(c);
            }
        }
        reach = next;
    }
    reach[name.len()]
}

/// fnmatch's _translate, part by part.
fn globs(pat: &[char]) -> Vec<Glob> {
    let n = pat.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let c = pat[i];
        i += 1;
        match c {
            '*' => {
                out.push(Glob::Star);
                while i < n && pat[i] == '*' {
                    i += 1;
                }
            }
            '?' => out.push(Glob::One),
            '[' => {
                let mut j = i;
                if j < n && pat[j] == '!' {
                    j += 1;
                }
                if j < n && pat[j] == ']' {
                    j += 1;
                }
                while j < n && pat[j] != ']' {
                    j += 1;
                }
                if j >= n {
                    out.push(Glob::Char('['));
                    continue;
                }
                out.push(set_of(set_chunks(pat, i, j)));
                i = j + 1;
            }
            _ => out.push(Glob::Char(c)),
        }
    }
    out
}

/// The parts of a set "[…]" (pat[i..j]) between the hyphens that make ranges, as _translate cuts them: a hyphen first
/// in the set (after a "!") or last in it is itself, so is one right after a range's end; a range that runs
/// backwards is taken out with its two ends.
fn set_chunks(pat: &[char], mut i: usize, j: usize) -> Vec<Vec<char>> {
    if !pat[i..j].contains(&'-') {
        return vec![pat[i..j].to_vec()];
    }
    let mut chunks: Vec<Vec<char>> = Vec::new();
    let mut k = if pat[i] == '!' { i + 2 } else { i + 1 };
    while let Some(at) = (k..j).find(|&x| pat[x] == '-') {
        chunks.push(pat[i..at].to_vec());
        i = at + 1;
        k = at + 3;
    }
    if i < j {
        chunks.push(pat[i..j].to_vec());
    } else if let Some(last) = chunks.last_mut() {
        last.push('-');
    }
    for k in (1..chunks.len()).rev() {
        if let (Some(&end), Some(&start)) = (chunks[k - 1].last(), chunks[k].first())
            && end > start
        {
            let after: Vec<char> = chunks[k][1..].to_vec();
            chunks[k - 1].pop();
            chunks[k - 1].extend(after);
            chunks.remove(k);
        }
    }
    chunks
}

/// The set the chunks make: a range between the last character of each and the first of the next, every other
/// character itself; a "!" first makes it the characters not in it.
fn set_of(mut chunks: Vec<Vec<char>>) -> Glob {
    if chunks.len() == 1 && chunks[0].is_empty() {
        return Glob::Never;
    }
    if chunks.len() == 1 && chunks[0] == ['!'] {
        return Glob::One;
    }
    let negated = chunks[0].first() == Some(&'!');
    if negated {
        chunks[0].remove(0);
    }
    let last = chunks.len() - 1;
    let mut ranges = Vec::new();
    for (k, chunk) in chunks.iter().enumerate() {
        for (x, &c) in chunk.iter().enumerate() {
            if k < last && x + 1 == chunk.len() {
                ranges.push((c, chunks[k + 1][0]));
            } else if !(k > 0 && x == 0) {
                ranges.push((c, c));
            }
        }
    }
    Glob::Set { negated, ranges }
}

/// urllib's _splittype: the scheme before the first ":" when no "/" comes before it (in lower case), and the rest.
fn split_type(address: &str) -> (Option<String>, &str) {
    match address.find([':', '/']) {
        Some(i) if i > 0 && address.as_bytes()[i] == b':' => {
            (Some(base::words::lower(&address[..i])), &address[i + 1..])
        }
        _ => (None, address),
    }
}

/// urllib's _splithost: after a "//", the text up to the first "/", "?" or "#" (Request's host, before unquote).
fn split_host(rest: &str) -> Option<&str> {
    let after = rest.strip_prefix("//")?;
    Some(&after[..after.find(['/', '?', '#']).unwrap_or(after.len())])
}

/// _parse_proxy: a proxy's address taken apart. An address with a scheme must have "//" after it (Err: urllib's
/// ValueError words); one without is all "user:password@host:port".
pub fn parse_proxy(proxy: &str) -> Result<ProxyAddress, String> {
    let (scheme, rest) = split_type(proxy);
    let (scheme, authority) = if !rest.starts_with('/') {
        (None, proxy)
    } else if !rest.starts_with("//") {
        return Err(format!("proxy URL with no authority: {}", url::py_repr(proxy)));
    } else {
        let end = match rest.find('@') {
            Some(at) => rest[at..].find('/').map(|e| at + e),
            None => rest[2..].find('/').map(|e| 2 + e),
        };
        (scheme, &rest[2..end.unwrap_or(rest.len())])
    };
    let (userinfo, host_port) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    let (user, password) = match userinfo {
        Some(info) => match info.split_once(':') {
            Some((user, password)) => (Some(user.to_owned()), Some(password.to_owned())),
            None => (Some(info.to_owned()), None),
        },
        None => (None, None),
    };
    Ok(ProxyAddress { scheme, user, password, host_port: host_port.to_owned() })
}

/// Python's int() of a text in base 10: white space around it, a sign, digits of any script, single "_" between
/// them. None when it is no number. One past 64 bits is held at the largest: Windows holds a port past 32 bits at its
/// largest too.
fn py_int(text: &str) -> Option<i64> {
    let t = base::words::strip(text);
    let (negative, digits) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
        return None;
    }
    let mut value: u64 = 0;
    for c in digits.chars().filter(|&c| c != '_') {
        value = value.saturating_mul(10).saturating_add(u64::from(base::words::digit_value(c)?));
    }
    let value = i64::try_from(value).unwrap_or(i64::MAX);
    Some(if negative { -value } else { value })
}

/// http.client's _get_hostport: "host:port" taken apart, the port as int() reads it (none after the ":", or no ":"
/// after the last "]": `default`), an IPv6 host's brackets taken off. Err: InvalidURL's words, as Sources shows them.
pub fn host_port(text: &str, default: i64) -> Result<(String, i64), String> {
    let (mut host, port) = match (text.rfind(':'), text.rfind(']')) {
        (Some(i), j) if j.is_none_or(|j| i > j) => {
            let after = &text[i + 1..];
            let port = match py_int(after) {
                Some(port) => port,
                None if after.is_empty() => default,
                None => return Err(format!("InvalidURL: nonnumeric port: '{after}'")),
            };
            (&text[..i], port)
        }
        _ => (text, default),
    };
    if host.len() >= 2 && host.starts_with('[') && host.ends_with(']') {
        host = &host[1..host.len() - 1];
    }
    Ok((host.to_owned(), port))
}

/// The port Windows connects to for a port number (Python gives getaddrinfo its digits, which Windows reads as an
/// unsigned 32-bit number, held at the largest past it, of which a port keeps the low 16 bits: 70000 is 4464, -1 is
/// 65535).
pub fn connect_port(port: i64) -> u16 {
    let read: u32 = if port >= 0 {
        u32::try_from(port).unwrap_or(u32::MAX)
    } else {
        u32::try_from(port.unsigned_abs()).map_or(u32::MAX, u32::wrapping_neg)
    };
    (read & 0xFFFF) as u16
}

/// http.client's check of a host it connects to: no space or control character (InvalidURL's words).
fn host_characters(host: &str) -> Result<(), String> {
    match host.chars().find(|&c| c <= ' ' || c == '\u{7F}') {
        Some(c) => Err(format!(
            "InvalidURL: URL can't contain control characters. {} (found at least {})",
            url::py_repr(host),
            url::py_repr(&c.to_string())
        )),
        None => Ok(()),
    }
}
