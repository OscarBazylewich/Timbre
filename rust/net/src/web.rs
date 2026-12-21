//! The one web client (ureq, with Windows' own TLS and certificate store, as 1.7.17's Python used Windows' store).
//! Redirects are followed here, one at a time, as urllib followed them (301, 302, 303, 307 and 308; 10 at most, the
//! same address 4 times at most), each new address checked first: a web address, and while the tests' write guard
//! is on, an address of this PC. Each request goes through the proxy urllib took for its address (`proxy`), never
//! while the guard is on. Failures keep 1.7.17's words, which Sources shows as the tooltip of "failed to load": the
//! app's own sentences, "HTTP Error 404: Not Found", and Windows' words for the connection in urllib's form
//! ("<urlopen error [WinError 10061] …>").

use std::collections::HashMap;
use std::io::{self, Read};
use std::time::{Duration, Instant};

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body, Proxy, ProxyProtocol, Timeout};

use crate::proxy::{Proxies, Way, WindowsProxy};
use crate::url;
use crate::{Fetch, Kind, Limits, NetError, Page};

/// The real web client. Made once and shared: it keeps connections open for the next request to the same site.
pub struct Web {
    agent: Agent,
    proxies: Proxies,
}

impl Default for Web {
    fn default() -> Web {
        Web::new()
    }
}

/// Where a failure happened: before the answer came (urllib wrapped those as "<urlopen error …>"), or while its
/// body was read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Answer,
    Body,
}

impl Web {
    /// The web client through the proxy the environment's variables name (no Windows proxy setting).
    pub fn new() -> Web {
        Web::with_proxies(Proxies::of_this_process(WindowsProxy::default()))
    }

    /// The web client through these proxies.
    pub fn with_proxies(proxies: Proxies) -> Web {
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        // (redirects, the HTTP status and the proxy are this module's: each address is checked before it is asked
        // for, and goes through the proxy urllib took for it, never one ureq reads from the environment itself)
        let config =
            Agent::config_builder().tls_config(tls).http_status_as_error(false).max_redirects(0).proxy(None).build();
        Web { agent: config.new_agent(), proxies }
    }

    /// The proxy a request for this address goes through (None: straight to the site); never one while the tests'
    /// guard is on (`guarded`): a proxy is a host other than this PC. Err: urllib's refusal, nothing sent.
    fn proxy_for(&self, url: &str, guarded: bool) -> Result<Option<Proxy>, NetError> {
        if guarded {
            return Ok(None);
        }
        let way = self.proxies.way(url).map_err(|words| NetError::new(Kind::Failed, words))?;
        ureq_proxy(&way)
    }

    fn call(
        &self,
        url: &str,
        limits: &Limits,
        user_agent: &str,
        left: Duration,
        proxy: Option<Proxy>,
    ) -> Result<ureq::http::Response<Body>, ureq::Error> {
        self.agent
            .get(url)
            .config()
            .user_agent(user_agent)
            // (urllib sent no Accept, and Accept-Encoding: identity: the files come as they are)
            .accept("")
            .accept_encoding("identity")
            .timeout_resolve(Some(limits.wait))
            .timeout_connect(Some(limits.wait))
            .timeout_per_read(Some(limits.wait))
            .timeout_per_write(Some(limits.wait))
            .timeout_per_call(Some(left))
            .proxy(proxy)
            .build()
            .call()
    }
}

/// The proxy of ureq's for a way of urllib's. ureq asks every proxy with CONNECT, where urllib sent an http address to
/// the proxy whole: a proxy that refuses CONNECT to port 80 refuses those addresses.
fn ureq_proxy(way: &Way) -> Result<Option<Proxy>, NetError> {
    let Way::Proxy { host, port, tls, login, .. } = way else { return Ok(None) };
    let host = if host.contains(':') { format!("[{host}]") } else { host.clone() };
    let mut proxy =
        Proxy::builder(if *tls { ProxyProtocol::Https } else { ProxyProtocol::Http }).host(&host).port(*port);
    if let Some((user, password)) = login {
        proxy = proxy.username(user).password(password);
    }
    // (a host ureq can't take is one urllib would have looked up in vain)
    proxy.build().map(Some).map_err(|_| NetError::new(Kind::Failed, "<urlopen error [Errno 11001] getaddrinfo failed>"))
}

impl Fetch for Web {
    fn get(&self, url: &str, limits: &Limits, user_agent: &str) -> Result<Page, NetError> {
        let deadline = Instant::now() + limits.total;
        let mut current = url.to_owned();
        let mut visited: HashMap<String, u32> = HashMap::new();
        loop {
            // (the fragment stays with the address, but isn't sent)
            let asked = current.rsplit_once('#').map_or(current.as_str(), |(before, _)| before).to_owned();
            this_pc_only(&asked)?;
            control_characters(&asked)?;
            let proxy = self.proxy_for(&asked, base::guard::is_on())?;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(NetError::new(Kind::Failed, limits.too_slow()));
            }
            let response = self
                .call(&asked, limits, user_agent, left, proxy)
                .map_err(|e| failed(e, Phase::Answer, &asked, limits))?;
            let status = response.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let headers = response.headers();
                if let Some(to) = headers.get("location").or_else(|| headers.get("uri")) {
                    let to = redirect_target(&current, to.as_bytes())?;
                    let seen = visited.get(&to).copied().unwrap_or(0);
                    if seen >= 4 || visited.len() >= 10 {
                        return Err(NetError::new(
                            Kind::Status(status),
                            format!(
                                "HTTP Error {status}: The HTTP server returned a redirect error that would lead to an \
                                 infinite loop.\nThe last 30x error message was:\n{}",
                                reason(status)
                            ),
                        ));
                    }
                    visited.insert(to.clone(), seen + 1);
                    current = to;
                    continue;
                }
            }
            if !(200..300).contains(&status) {
                return Err(NetError::new(Kind::Status(status), format!("HTTP Error {status}: {}", reason(status))));
            }
            let text = read_body(response.into_body(), &asked, limits, deadline)?;
            return Ok(Page { text, url: current });
        }
    }
}

/// The reason words of an HTTP status, as servers send them ("Not Found").
fn reason(status: u16) -> &'static str {
    ureq::http::StatusCode::from_u16(status).ok().and_then(|s| s.canonical_reason()).unwrap_or("")
}

/// The body, within the size limit and the time left; its bytes as UTF-8, any that aren't left out (Python's
/// decode("utf-8", "ignore")).
fn read_body(body: Body, url: &str, limits: &Limits, deadline: Instant) -> Result<String, NetError> {
    let mut reader = body.into_reader();
    let mut got: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let want = (1 << 16).min(limits.size + 1 - got.len());
        let n = reader.read(&mut buf[..want]).map_err(|e| failed(ureq::Error::from(e), Phase::Body, url, limits))?;
        if n == 0 {
            break;
        }
        got.extend_from_slice(&buf[..n]);
        if got.len() > limits.size {
            return Err(NetError::new(Kind::Failed, limits.too_large()));
        }
        if Instant::now() > deadline {
            return Err(NetError::new(Kind::Failed, limits.too_slow()));
        }
    }
    Ok(utf8_ignoring(&got))
}

/// UTF-8 text of these bytes, the bytes that aren't UTF-8 left out.
pub(crate) fn utf8_ignoring(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let (good, after) = rest.split_at(e.valid_up_to());
                out.push_str(std::str::from_utf8(good).unwrap_or_default());
                match e.error_len() {
                    Some(n) => rest = &after[n..],
                    None => return out,
                }
            }
        }
    }
}

/// The address a redirect sends the app to, as urllib made it: the Location (or URI) header's bytes, its address
/// with an empty path made "/", spaces, control characters and bytes past ASCII written as %XX, read relative to
/// the address that sent it. Err when it isn't a web address: nothing is asked of it.
fn redirect_target(from: &str, header: &[u8]) -> Result<String, NetError> {
    let refused = |to: &str| {
        NetError::new(
            Kind::Failed,
            format!(
                "<urlopen error the site sent the app to an address that is not a web page ({})>",
                base::words::cut(to, 80)
            ),
        )
    };
    // (http.client reads a header's bytes as Latin-1: one character a byte)
    let raw: String = header.iter().map(|&b| char::from(b)).collect();
    let mut parts = url::parse(&raw).map_err(|e| NetError::new(Kind::Failed, e))?;
    if !matches!(parts.scheme.as_str(), "http" | "https" | "") {
        return Err(refused(&raw));
    }
    if parts.path.is_empty() && !parts.netloc.is_empty() {
        parts.path = "/".to_owned();
    }
    let unparsed = url::unparse(&parts);
    let mut quoted = String::with_capacity(unparsed.len());
    for c in unparsed.chars() {
        let b = c as u32;
        if (0x21..=0x7E).contains(&b) {
            quoted.push(c);
        } else {
            quoted.push_str(&format!("%{b:02X}"));
        }
    }
    let to = url::join(from, &quoted).map_err(|e| NetError::new(Kind::Failed, e))?;
    match url::scheme(&to) {
        Ok(s) if s == "http" || s == "https" => Ok(to),
        _ => Err(refused(&to)),
    }
}

/// While the tests' write guard is on, only this PC's addresses (localhost, 127.x.x.x, [::1]): a test never reaches
/// another computer, whatever a site's list names.
fn this_pc_only(asked: &str) -> Result<(), NetError> {
    if !base::guard::is_on() {
        return Ok(());
    }
    let netloc = url::split(asked).ok().and_then(|p| p.netloc).unwrap_or_default();
    let host_port = netloc.rsplit_once('@').map_or(netloc.as_str(), |(_, h)| h);
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split_once(']').map_or(rest, |(h, _)| h)
    } else {
        host_port.rsplit_once(':').map_or(host_port, |(h, _)| h)
    }
    .to_ascii_lowercase();
    let here = host == "localhost"
        || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
        || host.parse::<std::net::Ipv6Addr>().is_ok_and(|ip| ip.is_loopback());
    if here {
        Ok(())
    } else {
        Err(NetError::new(Kind::Guard, format!("test guard: a connection outside this PC ({host})")))
    }
}

/// A space or a control character in the host or the rest of the address is refused before anything is sent, with
/// http.client's words (it never sent such a request).
fn control_characters(asked: &str) -> Result<(), NetError> {
    let after_scheme = asked.split_once(':').map_or(asked, |(_, rest)| rest);
    let (host, selector) = match after_scheme.strip_prefix("//") {
        Some(rest) => {
            let end = rest.find(['/', '#', '?']).unwrap_or(rest.len());
            (&rest[..end], &rest[end..])
        }
        None => ("", after_scheme),
    };
    for part in [host, selector] {
        if let Some(c) = part.chars().find(|&c| c <= ' ' || c == '\u{7F}') {
            return Err(NetError::new(
                Kind::Failed,
                format!(
                    "InvalidURL: URL can't contain control characters. {} (found at least {})",
                    url::py_repr(part),
                    url::py_repr(&c.to_string())
                ),
            ));
        }
    }
    Ok(())
}

/// Windows' words for an error of the system, as Python wrote them ("[WinError 10061] No connection could be made
/// because the target machine actively refused it"; a name that can't be looked up: "[Errno 11001] getaddrinfo
/// failed").
fn os_words(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(code) if (11001..=11004).contains(&code) => format!("[Errno {code}] getaddrinfo failed"),
        Some(code) => {
            let text = io::Error::from_raw_os_error(code).to_string();
            let words = text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text);
            format!("[WinError {code}] {}", words.trim_end_matches(|c: char| c <= ' ' || c == '.'))
        }
        None => e.to_string(),
    }
}

/// A failure of ureq in 1.7.17's words.
fn failed(e: ureq::Error, phase: Phase, url: &str, limits: &Limits) -> NetError {
    let wrapped = |words: String| match phase {
        Phase::Answer => format!("<urlopen error {words}>"),
        Phase::Body => words,
    };
    let words = match e {
        ureq::Error::Timeout(Timeout::PerCall | Timeout::Global | Timeout::RecvBody) => limits.too_slow(),
        ureq::Error::Timeout(Timeout::Resolve | Timeout::Connect) => "<urlopen error timed out>".to_owned(),
        ureq::Error::Timeout(_) => {
            if url.to_ascii_lowercase().starts_with("https:") { "The read operation timed out" } else { "timed out" }
                .to_owned()
        }
        ureq::Error::HostNotFound => "<urlopen error [Errno 11001] getaddrinfo failed>".to_owned(),
        ureq::Error::Io(e) => wrapped(os_words(&e)),
        ureq::Error::NativeTls(e) => wrapped(e.to_string()),
        ureq::Error::Protocol(e) => e.to_string(),
        ureq::Error::ConnectProxyFailed(said) => return proxy_refused(&said, url),
        other => wrapped(other.to_string()),
    };
    NetError::new(Kind::Failed, words)
}

/// A proxy that refused, or closed without an answer, in urllib's words. urllib sent an http address to the proxy
/// whole, so the proxy's refusal was that address's HTTP error (its 401 or 403 taken as the site's refusal, as
/// 1.7.17 took it); an https address went through CONNECT, so it was a tunnel that failed.
fn proxy_refused(said: &str, url: &str) -> NetError {
    let https = url.to_ascii_lowercase().starts_with("https:");
    let code = said
        .strip_prefix("proxy server responded ")
        .and_then(|rest| rest.split('/').next())
        .and_then(|code| code.parse::<u16>().ok());
    match (code, https) {
        (Some(code), false) => NetError::new(Kind::Status(code), format!("HTTP Error {code}: {}", reason(code))),
        (Some(code), true) => {
            NetError::new(Kind::Failed, format!("<urlopen error Tunnel connection failed: {code} {}>", reason(code)))
        }
        (None, true) => NetError::new(Kind::Failed, "<urlopen error Remote end closed connection without response>"),
        (None, false) => NetError::new(Kind::Failed, "Remote end closed connection without response"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_words_and_text_as_python_had_them() {
        // (a connection refused and a name that can't be looked up, as urllib said them on Windows)
        assert_eq!(
            os_words(&io::Error::from_raw_os_error(10061)),
            "[WinError 10061] No connection could be made because the target machine actively refused it"
        );
        assert_eq!(os_words(&io::Error::from_raw_os_error(11001)), "[Errno 11001] getaddrinfo failed");
        // (bytes that aren't UTF-8 left out, as decode("utf-8", "ignore"))
        assert_eq!(utf8_ignoring(b"a\xe2\x82(b\xff\xed\xa0\x80c\xe2\x82"), "a(bc");
        assert_eq!(utf8_ignoring("\u{b7} \u{2206}".as_bytes()), "\u{b7} \u{2206}");
    }

    /// The proxy of ureq's a request for `url` takes with these variables, while the guard is off; the protocol,
    /// host, port, user and password, or the refusal's words.
    fn proxy_of(variables: &[(&str, &str)], url: &str) -> Result<Option<(ProxyProtocol, String, u16, String)>, String> {
        let web = Web::with_proxies(Proxies::new(variables.iter().copied(), WindowsProxy::default()));
        web.proxy_for(url, false).map_err(|e| e.words).map(|p| {
            p.map(|p| {
                let login = format!("{}:{}", p.username().unwrap_or("-"), p.password().unwrap_or("-"));
                (p.protocol(), p.host().to_owned(), p.port(), login)
            })
        })
    }

    #[test]
    fn each_request_through_the_proxy_urllib_took() {
        let https = [("HTTPS_PROXY", "http://u:p%40ss@p.test:3128"), ("HTTP_PROXY", "https://t.test")];
        let web = Web::with_proxies(Proxies::new(https.iter().copied(), WindowsProxy::default()));
        // (the tests' guard: none, whatever the variables say)
        assert!(web.proxy_for("https://a.test/", true).is_ok_and(|p| p.is_none()));
        assert_eq!(
            proxy_of(&https, "https://a.test/"),
            Ok(Some((ProxyProtocol::Http, "p.test".to_owned(), 3128, "u:p@ss".to_owned())))
        );
        assert_eq!(
            proxy_of(&[("HTTP_PROXY", "https://t.test")], "http://a.test/"),
            Ok(Some((ProxyProtocol::Https, "t.test".to_owned(), 443, "-:-".to_owned())))
        );
        assert_eq!(
            proxy_of(&[("HTTPS_PROXY", "http://user@[::1]:3128")], "https://a.test/"),
            Ok(Some((ProxyProtocol::Http, "[::1]".to_owned(), 3128, "-:-".to_owned())))
        );
        assert_eq!(
            proxy_of(&[("HTTPS_PROXY", "http://p.test:3128"), ("NO_PROXY", "a.test")], "https://a.test/"),
            Ok(None)
        );
        assert_eq!(
            proxy_of(&[("HTTP_PROXY", "socks5://k.test:1080")], "http://a.test/"),
            Err("<urlopen error unknown url type: socks5>".to_owned())
        );
        assert_eq!(
            proxy_of(&[("HTTP_PROXY", "http://p^test:1")], "http://a.test/"),
            Err("<urlopen error [Errno 11001] getaddrinfo failed>".to_owned())
        );
    }

    #[test]
    fn a_proxy_that_refuses_in_urllib_s_words() {
        let words = |said: &str, url: &str| {
            let e = proxy_refused(said, url);
            (e.status(), e.words)
        };
        // (an http address was the proxy's page: its HTTP error; an https address, a tunnel that failed)
        assert_eq!(
            words("proxy server responded 407/407", "http://a.test/"),
            (Some(407), "HTTP Error 407: Proxy Authentication Required".to_owned())
        );
        assert_eq!(
            words("proxy server responded 403/403", "HTTPS://a.test/"),
            (None, "<urlopen error Tunnel connection failed: 403 Forbidden>".to_owned())
        );
        assert_eq!(
            words("proxy server did not respond", "https://a.test/"),
            (None, "<urlopen error Remote end closed connection without response>".to_owned())
        );
        assert_eq!(
            words("proxy server did not respond", "http://a.test/"),
            (None, "Remote end closed connection without response".to_owned())
        );
    }
}
