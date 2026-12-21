//! Web addresses taken apart, joined and quoted as Python's urllib.parse did it (Python 3.14.7, which 1.7.17 ran on),
//! so every address the app makes from a site's own words (its config file, its phone book, its folders, a page that
//! moved) is the one 1.7.17 made, character for character, and the same addresses are refused with the same words.

/// An address in its five parts (urllib.parse.urlsplit). A part that isn't there is None: "http://a" has no query,
/// "http://a?" an empty one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub scheme: Option<String>,
    pub netloc: Option<String>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// An address in urllib.parse.urlparse's six parts, each "" when it isn't there ("params" is what follows a ";" in
/// the path's last part).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub params: String,
    pub query: String,
    pub fragment: String,
}

const USES_RELATIVE: &[&str] = &[
    "", "ftp", "http", "gopher", "nntp", "imap", "wais", "file", "https", "shttp", "mms", "prospero", "rtsp", "rtsps",
    "rtspu", "sftp", "svn", "svn+ssh", "ws", "wss",
];
const USES_NETLOC: &[&str] = &[
    "",
    "ftp",
    "http",
    "gopher",
    "nntp",
    "telnet",
    "imap",
    "wais",
    "file",
    "mms",
    "https",
    "shttp",
    "snews",
    "prospero",
    "rtsp",
    "rtsps",
    "rtspu",
    "rsync",
    "svn",
    "svn+ssh",
    "sftp",
    "nfs",
    "git",
    "git+ssh",
    "ws",
    "wss",
    "itms-services",
];
const USES_PARAMS: &[&str] = &[
    "", "ftp", "hdl", "prospero", "http", "imap", "https", "shttp", "rtsp", "rtsps", "rtspu", "sip", "sips", "mms",
    "sftp", "tel",
];

/// The characters whose NFKC form holds "/", "?", "#", "@" or ":" (Unicode 16.0, Python 3.14.7's; listed by
/// unicodedata over every character): a host holding one is refused, as urllib.parse refuses it (a "℀" read as "a/c"
/// would move the address to another host).
const NFKC_DELIMITERS: &[char] = &[
    '\u{2047}', '\u{2048}', '\u{2049}', '\u{2100}', '\u{2101}', '\u{2105}', '\u{2106}', '\u{2A74}', '\u{FE13}',
    '\u{FE16}', '\u{FE55}', '\u{FE56}', '\u{FE5F}', '\u{FE6B}', '\u{FF03}', '\u{FF0F}', '\u{FF1A}', '\u{FF1F}',
    '\u{FF20}',
];

fn scheme_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')
}

/// The address's parts (urllib.parse.urlsplit): the spaces and control characters before it and every tab and line
/// break in it left out, its scheme in lower case. Err with Python's words for a host it refuses ("Invalid IPv6
/// URL").
pub fn split(url: &str) -> Result<Parts, String> {
    let url: String =
        url.trim_start_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).collect();
    let mut scheme = None;
    let mut rest = url.as_str();
    if let Some(i) = url.find(':')
        && i > 0
        && url.starts_with(|c: char| c.is_ascii_alphabetic())
        && url[..i].chars().all(scheme_char)
    {
        scheme = Some(url[..i].to_ascii_lowercase());
        rest = &url[i + 1..];
    }
    let mut netloc = None;
    if rest.starts_with("//") {
        let end = rest[2..].find(['/', '?', '#']).map_or(rest.len(), |j| j + 2);
        let n = &rest[2..end];
        if n.contains('[') != n.contains(']') {
            return Err("Invalid IPv6 URL".to_owned());
        }
        if n.contains('[') {
            check_bracketed_netloc(n)?;
        }
        netloc = Some(n.to_owned());
        rest = &rest[end..];
    }
    let mut fragment = None;
    if let Some((before, after)) = rest.split_once('#') {
        fragment = Some(after.to_owned());
        rest = before;
    }
    let mut query = None;
    if let Some((before, after)) = rest.split_once('?') {
        query = Some(after.to_owned());
        rest = before;
    }
    if let Some(n) = &netloc
        && n.chars().filter(|c| !matches!(c, '@' | ':' | '#' | '?')).any(|c| NFKC_DELIMITERS.contains(&c))
    {
        return Err(format!("netloc '{n}' contains invalid characters under NFKC normalization"));
    }
    Ok(Parts { scheme, netloc, path: rest.to_owned(), query, fragment })
}

/// The scheme of an address in lower case ("" when it has none), as urllib.parse.urlsplit gives it.
pub fn scheme(url: &str) -> Result<String, String> {
    Ok(split(url)?.scheme.unwrap_or_default())
}

fn check_bracketed_netloc(netloc: &str) -> Result<(), String> {
    let host_and_port = netloc.rsplit_once('@').map_or(netloc, |(_, h)| h);
    let host = match host_and_port.split_once('[') {
        Some((before, bracketed)) => {
            if !before.is_empty() {
                return Err("Invalid IPv6 URL".to_owned());
            }
            let (host, port) = bracketed.split_once(']').unwrap_or((bracketed, ""));
            if !port.is_empty() && !port.starts_with(':') {
                return Err("Invalid IPv6 URL".to_owned());
            }
            host
        }
        None => host_and_port.split_once(':').map_or(host_and_port, |(h, _)| h),
    };
    check_bracketed_host(host)
}

fn check_bracketed_host(host: &str) -> Result<(), String> {
    if let Some(rest) = host.strip_prefix(['v', 'V']) {
        let hex = rest.chars().take_while(char::is_ascii_hexdigit).count();
        let after = &rest[hex..];
        let ok = hex > 0 && after.starts_with('.') && after.len() > 1 && !after[1..].contains('\n');
        return if ok { Ok(()) } else { Err("IPvFuture address is invalid".to_owned()) };
    }
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return Err("An IPv4 address cannot be in brackets".to_owned());
    }
    // (Python's IPv6 address may end in "%" and a scope, which Rust's parser doesn't take)
    let ok = match host.split_once('%') {
        Some((address, scope)) => {
            !scope.is_empty() && !scope.contains('%') && address.parse::<std::net::Ipv6Addr>().is_ok()
        }
        None => host.parse::<std::net::Ipv6Addr>().is_ok(),
    };
    if ok { Ok(()) } else { Err(format!("{} does not appear to be an IPv4 or IPv6 address", py_repr(host))) }
}

/// The parts put together again (urllib.parse's _urlunsplit).
fn unsplit(
    scheme: Option<&str>,
    netloc: Option<&str>,
    path: &str,
    query: Option<&str>,
    fragment: Option<&str>,
) -> String {
    let mut url = path.to_owned();
    if let Some(n) = netloc {
        if !url.is_empty() && !url.starts_with('/') {
            url.insert(0, '/');
        }
        url = format!("//{n}{url}");
    } else if url.starts_with("//") {
        url = format!("//{url}");
    }
    if let Some(s) = scheme.filter(|s| !s.is_empty()) {
        url = format!("{s}:{url}");
    }
    if let Some(q) = query {
        url.push('?');
        url.push_str(q);
    }
    if let Some(f) = fragment {
        url.push('#');
        url.push_str(f);
    }
    url
}

/// An address read relative to another, as urllib.parse.urljoin reads it ("../data/" from a page's address, a
/// config's folder, a moved page's new address).
pub fn join(base: &str, url: &str) -> Result<String, String> {
    if base.is_empty() {
        return Ok(url.to_owned());
    }
    if url.is_empty() {
        return Ok(base.to_owned());
    }
    let b = split(base)?;
    let u = split(url)?;
    let scheme = u.scheme.clone().or_else(|| b.scheme.clone());
    if scheme != b.scheme || scheme.as_deref().is_some_and(|s| !USES_RELATIVE.contains(&s)) {
        return Ok(url.to_owned());
    }
    let scheme = scheme.as_deref();
    let mut netloc = u.netloc.as_deref();
    if scheme.is_none_or(|s| s.is_empty() || USES_NETLOC.contains(&s)) {
        if netloc.is_some_and(|n| !n.is_empty()) {
            return Ok(unsplit(scheme, netloc, &u.path, u.query.as_deref(), u.fragment.as_deref()));
        }
        netloc = b.netloc.as_deref();
    }
    let (mut query, mut fragment) = (u.query.as_deref(), u.fragment.as_deref());
    if u.path.is_empty() {
        if query.is_none() {
            query = b.query.as_deref();
            if fragment.is_none() {
                fragment = b.fragment.as_deref();
            }
        }
        return Ok(unsplit(scheme, netloc, &b.path, query, fragment));
    }
    let mut segments: Vec<&str> = if u.path.starts_with('/') {
        u.path.split('/').collect()
    } else {
        let mut parts: Vec<&str> = b.path.split('/').collect();
        if parts.last() != Some(&"") {
            parts.pop();
        }
        parts.extend(u.path.split('/'));
        parts
    };
    if !u.path.starts_with('/') && segments.len() > 2 {
        // (the empty parts between the first and the last left out: they would double a "/")
        let last = segments.len() - 1;
        let middle: Vec<&str> = segments[1..last].iter().copied().filter(|s| !s.is_empty()).collect();
        segments = [&segments[..1], &middle[..], &segments[last..]].concat();
    }
    let mut resolved: Vec<&str> = Vec::new();
    for seg in &segments {
        match *seg {
            ".." => {
                resolved.pop();
            }
            "." => {}
            other => resolved.push(other),
        }
    }
    if matches!(segments.last(), Some(&".") | Some(&"..")) {
        resolved.push("");
    }
    let path = resolved.join("/");
    Ok(unsplit(scheme, netloc, if path.is_empty() { "/" } else { &path }, query, fragment))
}

/// The address's six parts (urllib.parse.urlparse).
pub fn parse(url: &str) -> Result<Parsed, String> {
    let p = split(url)?;
    let scheme = p.scheme.unwrap_or_default();
    let (path, params) = if USES_PARAMS.contains(&scheme.as_str()) && p.path.contains(';') {
        let cut = match p.path.rfind('/') {
            Some(slash) => p.path[slash..].find(';').map(|j| slash + j),
            None => p.path.find(';'),
        };
        match cut {
            Some(i) => (p.path[..i].to_owned(), p.path[i + 1..].to_owned()),
            None => (p.path.clone(), String::new()),
        }
    } else {
        (p.path.clone(), String::new())
    };
    Ok(Parsed {
        scheme,
        netloc: p.netloc.unwrap_or_default(),
        path,
        params,
        query: p.query.unwrap_or_default(),
        fragment: p.fragment.unwrap_or_default(),
    })
}

/// The six parts put together again (urllib.parse.urlunparse): "//" kept before an empty host for a scheme that
/// has hosts and a path that is empty or starts with "/", an empty query or fragment left out.
pub fn unparse(p: &Parsed) -> String {
    let netloc = if !p.netloc.is_empty() {
        Some(p.netloc.as_str())
    } else if !p.scheme.is_empty()
        && USES_NETLOC.contains(&p.scheme.as_str())
        && (p.path.is_empty() || p.path.starts_with('/'))
    {
        Some("")
    } else {
        None
    };
    let path = if p.params.is_empty() { p.path.clone() } else { format!("{};{}", p.path, p.params) };
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    unsplit(some(&p.scheme).as_deref(), netloc, &path, some(&p.query).as_deref(), some(&p.fragment).as_deref())
}

/// A text made safe for an address (urllib.parse.quote with its "/" kept): each byte of its UTF-8 but letters,
/// digits, "_.-~" and "/" written as %XX.
pub fn quote(text: &str) -> String {
    quote_keeping(text, "/")
}

/// quote() keeping the ASCII characters of `safe` as they are.
pub fn quote_keeping(text: &str, safe: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"_.-~".contains(&b) || (b < 128 && safe.as_bytes().contains(&b)) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// urllib.parse.unquote: in each run of ASCII characters every %XX (two hexadecimal digits) made its byte and the
/// bytes read as UTF-8 (a byte that can't be read made "\u{FFFD}"); characters past ASCII stay as they are.
pub fn unquote(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let ascii = rest.find(|c: char| !c.is_ascii()).unwrap_or(rest.len());
        let (run, after) = rest.split_at(ascii);
        let b = run.as_bytes();
        let mut bytes = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%'
                && let Some(byte) = hex_pair(&b[i + 1..])
            {
                bytes.push(byte);
                i += 3;
            } else {
                bytes.push(b[i]);
                i += 1;
            }
        }
        out.push_str(&String::from_utf8_lossy(&bytes));
        let other = after.find(|c: char| c.is_ascii()).unwrap_or(after.len());
        out.push_str(&after[..other]);
        rest = &after[other..];
    }
    out
}

/// The byte two hexadecimal digits at the start of `b` write.
fn hex_pair(b: &[u8]) -> Option<u8> {
    let digit = |x: u8| char::from(x).to_digit(16);
    match b {
        [hi, lo, ..] => Some((digit(*hi)? * 16 + digit(*lo)?) as u8),
        _ => None,
    }
}

/// What Python's repr() writes for a text, for error words that quote one: in single quotes (double when it holds a
/// single quote and no double one), with a backslash before the quote and a backslash, and \t, \n, \r, \xNN, \uNNNN
/// for characters that don't print (control and format characters, spaces other than " ", line separators, private
/// use).
pub fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7F => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if c.is_ascii() => out.push(c),
            c if !printable(c) => {
                let cp = c as u32;
                if cp <= 0xFF {
                    out.push_str(&format!("\\x{cp:02x}"));
                } else if cp <= 0xFFFF {
                    out.push_str(&format!("\\u{cp:04x}"));
                } else {
                    out.push_str(&format!("\\U{cp:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Whether Python's repr() shows a character that isn't ASCII as itself (str.isprintable): not a control character,
/// a format character, a space other than " ", a line or paragraph separator, or private use. (Unassigned code
/// points, which Python also escapes, are shown as they are here.)
fn printable(c: char) -> bool {
    let cp = c as u32;
    !((0x80..=0xA0).contains(&cp)
        || base::words::is_space(c)
        || base::words::is_format(c)
        || (0xE000..=0xF8FF).contains(&cp)
        || cp >= 0xF0000)
}
