"""Records what the app does today with web addresses and the online lists, as the fixtures the Rust net and
databases crates are checked against (rust/net/tests/fixtures/net.json, rust/databases/tests/fixtures/lists.json).
Run it again after a change to net.py or eq\\databases.py's lists:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_databases_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions. Nothing is downloaded: databases._get, the one
place the lists come from, is stood in for by saved answers made by hand (SAVED below: graph sites' pages, config
files and phone books, a modernGraphTool site, a page that moved, AutoEq's file tree, squig.link's list), which go into
the fixture too, so the Rust tests serve the same answers through net's StandIn. Recorded:
- net: urllib.parse's urljoin, urlsplit, urlparse, urlunparse and quote over a table of addresses (the addresses the
  app makes from a site's words), repr() of texts, net.check's words; the proxy urllib chooses (getproxies_environment
  and getproxies_registry, proxy_bypass_environment, proxy_bypass_registry and _proxy_bypass_winreg_override, fnmatch,
  _parse_proxy, unquote, http.client's _get_hostport) over tables of variables and Internet Settings values, whole
  requests through databases._OPENER's handlers, stopped where they would connect (nothing is sent), the proxies the
  opener took from a process's own variables (getproxies, odd names among them), and what it did on the connection
  through a proxy, step by step (TLS to the proxy or to the site through a CONNECT), its socket and TLS stood in for.
  The variables and winreg are stood in for: the PC's own variables and registry are never read;
- the lists: each saved graph site's config (_squig_config) and list (_index_squig), phone-book entries
  (_phone_variants, with prefixes of letters whose case rules are Python's own), JavaScript read as the app reads it
  (_js_literal_to_json, _strip_comments, _bracketed), target groups (_clean_targets), AutoEq's tree (_index_autoeq)
  from good and odd answers, squig.link's list (directory) from good and odd answers, entry ids (entry_base,
  assign_ids) with names outside ASCII, device types, the databases the app knows (with the tests' squigsites.json),
  added databases, the lists file read (load_cache) and written (_save_cache), json.loads' error words, the list-only
  marks and links, and whole refreshes (refresh_now) of the tests' lists (tests\\fixtures\\db) with saved answers,
  errors and marks: the status, every entry with its id and link, and the lists file's text after.
An error is kept as {"raises": its type's name, "words": str(error)}. Times come from fixed_clock(). The copy goes to
the Recycle Bin at the end.
"""
import base64
import contextlib
import fnmatch
import http.client
import inspect
import io
import json
import os
import shutil
import socket
import ssl
import sys
import types
import urllib.error
import urllib.parse
import urllib.request

from fixtures_common import FIXED_TIME, ROOT, app_copy, fixed_clock, from_copy, write_fixture

OUT_NET = os.path.join(ROOT, "rust", "net", "tests", "fixtures", "net.json")
OUT_LISTS = os.path.join(ROOT, "rust", "databases", "tests", "fixtures", "lists.json")


def attempt(fn):
    """fn()'s answer, or {"raises": the error's type, "words": its words} when it raises."""
    try:
        return fn()
    except Exception as e:  # noqa: BLE001 - (every error is recorded, by its type and words)
        return {"raises": type(e).__name__, "words": str(e)}


# ---------------------------------------------------------------- net: addresses

BASES = ["https://squig.link/", "https://squig.link/hp.html", "https://a.test/iems/", "https://a.test/iems/index.html",
         "https://a.test/iems/index.html?lang=en#top", "https://a.test", "http://a.test/b/c/d;p?q#f",
         "https://graph.hangout.audio/iem/5128/", "https://listener800.github.io/5128iem.html", "", "/rel/path",
         "https://user:pw@a.test:8080/x/y", "file:///C:/x/y.html"]
RELATIVES = ["data/", "./data/phones", "./data/target/", "../data/", "../../../../x", "/abs/path", "//other.test/x",
             "https://b.test/new/", "http://b.test", "?q=1", "#frag", "", ".", "..", "./", "../", "a/./b/../c",
             "data//x", "config.js?v=3", "assets/js/config.js", "./config.js?cachebust", "phone_book.json",
             "data/phone book.json", "dåta/ü.json", " data/x", "data/x ", "file:///C:/Windows/win.ini", "ftp://x/a",
             "data:text/plain,hi", "javascript:alert(1)", "mailto:a@b.c", "HTTPS://B.TEST/Up", "https:rel/x",
             "//", "///x", "x:y", "1x:y", "a%20b/c", "\\\\host\\share", "https://[::1]/x", "https://[::1/x",
             "https://[1.2.3.4]/", "https://[v1.x]/", "https://h\u2100st/x", "https://h\uff0fst/", "data/\tx\ny",
             ";p", "x;y/z", "https://a.test/?", "https://a.test/#"]
ADDRESSES = sorted(set(BASES + RELATIVES + [
    "https://squig.link/squigsites.json", "  https://a.test/x", "\x00https://a.test", "HtTp://A.test/B",
    "https://a.test:99999/", "https://a.test/a b", "https://a.test/\u00e9", "https://a.test/x;y?z#w",
    "http://a.test/x;y", "x/y;z", "https://a.test/x/;y/z", "https:", "https://", "http:/x", "<URL:https://a.test/>",
    "https://\u00fcnic\u00f6de.test/p", "https://a.test]/", "https://[::1]x/", "https://[fe80::1%25eth0]/",
    "https://[fe80::1%eth0]/", "https://[::1]:80/", "https://u@[::1]/"])) + [""]
QUOTES = ["Truthear Gate", "Aria 2023 L", "HD 600 (2020)", "measurements/oratory1990/data/over-ear/HD 600.csv",
          "\u0394 10dB", "Ünïcöde €", "a+b&c=d", "100%", "x/y?z#w", "~_.-", "tab\there", "emoji \U0001f600", "",
          "Loak2 TS Closed (Brass)", "Harman, 2019", "quote\"s 'and' backslash\\"]
REPRS = ["abc", "a'b", 'a"b', "a'b\"c", "tab\t", "nl\n\r", "\x00\x1f\x7f", "\u00a0\u3000\u2028", "\u200b\u202e",
         "\ue000", "\U000f0000", "é€😀", "back\\slash", "/a b", " "]


def record_net():
    import net
    out = {"join": [[b, u, attempt(lambda b=b, u=u: urllib.parse.urljoin(b, u))] for b in BASES for u in RELATIVES]}
    out["split"] = [[a, attempt(lambda a=a: list(urllib.parse._urlsplit(a, None, True)))] for a in ADDRESSES]
    out["parse"] = [[a, attempt(lambda a=a: list(urllib.parse.urlparse(a)))] for a in ADDRESSES]
    parts = [p for _a, p in out["parse"] if isinstance(p, list)]
    out["unparse"] = [[p, urllib.parse.urlunparse(p)] for p in parts]
    out["quote"] = [[q, urllib.parse.quote(q)] for q in QUOTES]
    out["repr"] = [[r, repr(r)] for r in REPRS]
    was = net.offline()
    net.set_offline(True)
    out["check"] = [[w, attempt(lambda w=w: net.check(w))] for w in (None, "", "The list", "Files from the online databases")]
    net.set_offline(was)
    out["offline websites"] = net.OFFLINE_WEBSITES
    from eq import databases
    out["user agent"] = databases.UA
    import paths
    out["version"] = paths.VERSION
    out["proxy"] = record_proxy(databases)
    return out


# ---------------------------------------------------------------- net: the proxy

# (variables as [name, value], in Windows' order; registry values {name: value}, a value left out is missing)
ENVIRONMENTS = [
    [], [["HTTP_PROXY", "http://proxy.test:3128"]], [["http_proxy", "http://proxy.test:3128"]],
    [["Https_Proxy", "proxy.test:8080"]], [["HTTP_PROXY", ""]], [["ALL_PROXY", "http://a.test:1"], ["NO_PROXY", "*"]],
    [["REQUEST_METHOD", "GET"], ["HTTP_PROXY", "http://h.test:1"], ["HTTPS_PROXY", "http://s.test:2"]],
    [["request_method", ""], ["HTTP_PROXY", "http://h.test:1"]], [["_PROXY", "x"]], [["PROXY", "x"]],
    [["XPROXY", "x"]], [["NPM_CONFIG_PROXY", "http://n.test:1"]],
    [["http_proxy", "http://a.test:1"], ["HTTP_PROXY", "http://b.test:2"]], [["\u017f_proxy", "x"]],
    [["\u00ff_Proxy", "x"]], [["NO_PROXY", "a.test"]], [["HTTPS_PROXY", "  http://p.test:1  "]],
    [["PATH", "C:\\x"], ["HTTPS_PROXY", "http://p.test:1"], ["no_proxy", ".test, b.example"]]]
REGISTRIES = [
    {}, {"ProxyEnable": 0, "ProxyServer": "proxy.test:8080"}, {"ProxyEnable": 1},
    {"ProxyEnable": 1, "ProxyServer": "proxy.test:8080"}, {"ProxyEnable": 2, "ProxyServer": "proxy.test:8080"},
    {"ProxyEnable": "0", "ProxyServer": "proxy.test:8080"}, {"ProxyEnable": "", "ProxyServer": "proxy.test:8080"},
    {"ProxyServer": "proxy.test:8080"},
    {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;https=s.test:2;ftp=f.test:3"},
    {"ProxyEnable": 1, "ProxyServer": "https=s.test:2"}, {"ProxyEnable": 1, "ProxyServer": "socks=k.test:1080"},
    {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;socks=k.test:1080"},
    {"ProxyEnable": 1, "ProxyServer": "socks=socks5://k.test:1080"},
    {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;https=s.test:2;"},
    {"ProxyEnable": 1, "ProxyServer": ";http=h.test:1"}, {"ProxyEnable": 1, "ProxyServer": "http=https://h.test:443"},
    {"ProxyEnable": 1, "ProxyServer": "HTTP=h.test:1"}, {"ProxyEnable": 1, "ProxyServer": ""},
    {"ProxyEnable": 1, "ProxyServer": "proxy.test"}, {"ProxyEnable": 1, "ProxyServer": "http://proxy.test:8080"},
    {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;http=h2.test:2"},
    {"ProxyEnable": 1, "ProxyServer": "gopher=g.test:70"}, {"ProxyEnable": 1, "ProxyServer": "socks=k.test:1080;https="},
    {"ProxyEnable": 1, "ProxyServer": "  proxy.test:8080  "}, {"ProxyEnable": 1, "ProxyServer": "a=b=c;http=x:1"}]
BYPASS_ENVIRONMENT = [
    ["a.test", None], ["a.test", "*"], ["a.test", " * "], ["a.test", "a.test"], ["A.Test", "a.test"],
    ["a.test", "A.TEST"], ["sub.a.test", "a.test"], ["sub.a.test", ".a.test"], ["a.test", ".a.test"],
    ["nota.test", "a.test"], ["a.test:8443", "a.test"], ["a.test:8443", "a.test:8443"], ["a.test:8443", "a.test:443"],
    ["a.test", "b.test, a.test"], ["a.test", ",,"], ["a.test.", "."], ["[::1]:8080", "::1"], ["[::1]", "[::1]"],
    ["\u00fc.test", "\u00dc.TEST"], ["user@a.test", "a.test"], ["a.test", "a.test\t"], ["a.test", "a.test ,"],
    ["a.test:", "a.test"], ["a.test:x", "a.test"], ["\u0130.test", "i\u0307.test"]]
BYPASS_REGISTRY = [
    ["intranet", {"ProxyEnable": 1, "ProxyOverride": "<local>"}], ["intranet", {"ProxyEnable": 0, "ProxyOverride": "<local>"}],
    ["intranet", {"ProxyOverride": "<local>"}], ["intranet", {"ProxyEnable": 1}],
    ["intranet", {"ProxyEnable": 1, "ProxyOverride": ""}], ["a.test", {"ProxyEnable": "x", "ProxyOverride": "*.test"}]]
OVERRIDES = [
    ["intranet", "<local>"], ["intranet:8080", "<local>"], ["a.test", "<local>"], ["a.test", "*.test"],
    ["A.TEST", "*.test"], ["a.test", "*.TEST"], ["a.test:443", "*.test"], ["a.test", " *.test ; b.test"],
    ["192.168.1.5", "192.168.*"], ["10.0.0.1", "192.168.*"], ["a.test", ";;"], ["", ";"], ["a.test", "<LOCAL>"],
    ["intranet", "<LOCAL>"], ["test", "*.test"], ["a.b.test", "*.test"], ["[::1]:8080", "<local>"],
    ["a.test", "b.test;<local>;*.test"]]
GLOBS = [
    ["a.test", "a.tes?"], ["a.test", "[ab].test"], ["c.test", "[!ab].test"], ["a.test", "[!ab].test"],
    ["b.test", "[a-c].test"], ["d.test", "[a-c].test"], ["-.test", "[a-].test"], ["a.test", "[z-a].test"],
    ["x.test", "[!z-a].test"], ["[.test", "[.test"], ["a/b", "a\\b"], ["a\\b", "a/b"], ["a.test", "*"],
    ["a.test", ""], ["", ""], ["a.test", "a.test."], ["\u00fc.test", "\u00dc.test"], ["\u1e9e.test", "\u00df.test"],
    ["a]b.test", "a[]]b.test"], ["a[!]b", "a[!]b"], ["a!b", "a[!]b"], ["-", "[a-c-e]"], ["d", "[a-c-e]"],
    ["e", "[a-c-e]"], ["b", "[a-c-e]"], ["a\\b", "a[\\]b"], ["z", "[a--z]"], ["a", "[a--z]"], ["-", "[!--z]"],
    ["!", "[!--z]"], ["c", "[!b-ac-e]"], ["f", "[!b-ac-e]"], ["^", "[^a]"], ["b", "[]-a]"], ["]", "[]-a]"],
    ["a*b", "a[*]b"], ["axxb", "a**b"], ["ab", "a*?*b"], ["a\nb", "a?b"], ["a\nb", "a*b"], ["x", "[!]"], ["ab", "a[!b"],
    ["a.TEST", "A.test"], ["\u0130.test", "i\u0307.test"], ["a&&b", "a[&&]&b"]]
PROXY_URLS = [
    "http://proxy.test:3128", "http://proxy.test:3128/", "http://proxy.test:3128/path", "proxy.test:3128", "proxy.test",
    "HTTP://Proxy.Test:3128", "https://p.test:443", "socks5://p.test:1080", "http://user:pass@p.test:3128",
    "http://user@p.test:3128", "http://user:@p.test:3128", "http://:pass@p.test:3128",
    "http://us%40er:pa%3Ass@p.test:3128", "http://u@x@p.test/y", "user:pass@p.test:3128", "http:/p.test",
    "http:p.test:1", "/p.test", "//p.test:1", "http://", "http://[::1]:3128", "", "http://p.test:3128?x",
    "http://p.test#f/x", "http://a:b:c@p.test:1"]
UNQUOTES = ["a%2Etest", "a%2etest", "%", "%4", "%zz", "%41%42", "\u00fc%41", "%C3%BC", "%C3", "%FF", "a%2", "%%41",
            "100%25", "", "%E2%82%AC", "%e2%82", "x%C3%BCy%C3", "%ED%A0%80", "%C3\u00fc%BC", "no escapes"]
HOST_PORTS = [
    ["p.test:3128", 80], ["p.test", 80], ["p.test", 443], ["p.test:", 443], ["[::1]:8080", 80], ["[::1]", 443],
    ["[::1", 80], ["p.test:abc", 80], ["p.test: 81", 80], ["p.test:8_0", 80], ["p.test:\u0668\u0660", 80],
    ["p.test:70000", 80], ["p.test:-1", 80], ["p.test:+5", 80], ["", 80], ["a:b:c", 80], ["p.test:0x50", 80],
    ["p.test:2147483648", 80], ["p.test:1099511627776", 80], ["p.test:-2147483649", 80], ["p.test:8__0", 80],
    ["[]", 80], ["[::1]:", 80]]
PROXY_ON = {"ProxyEnable": 1, "ProxyServer": "proxy.test:8080"}
ROUTES = [
    [[], {}, "https://squig.link/"], [[], PROXY_ON, "https://squig.link/squigsites.json"],
    [[], PROXY_ON, "http://a.test/x"], [[], PROXY_ON, "HTTPS://A.test/"],
    [[], dict(PROXY_ON, ProxyOverride="<local>;*.squig.link"), "https://x.squig.link/"],
    [[], dict(PROXY_ON, ProxyOverride="<local>;*.squig.link"), "https://squig.link/"],
    [[], dict(PROXY_ON, ProxyOverride="<local>;*.squig.link"), "http://intranet/x"],
    [[], dict(PROXY_ON, ProxyOverride="<local>;*.squig.link"), "https://a.test:8443/x"],
    [[], dict(PROXY_ON, ProxyOverride="<local>"), "http://[::1]:8080/"],
    [[], dict(PROXY_ON, ProxyOverride="192.168.*"), "http://192.168.1.10/"],
    [[], dict(PROXY_ON, ProxyOverride=""), "http://intranet/"],
    [[], {"ProxyEnable": 0, "ProxyServer": "proxy.test:8080", "ProxyOverride": "<local>"}, "http://intranet/"],
    [[["HTTPS_PROXY", "http://user:p%40ss@env.test:3128"]], PROXY_ON, "https://a.test/"],
    [[["HTTPS_PROXY", "http://env.test:3128"]], PROXY_ON, "http://a.test/"],
    [[["NO_PROXY", "a.test"]], PROXY_ON, "https://b.test/"],
    [[["ALL_PROXY", "http://a.test:1"]], PROXY_ON, "https://b.test/"],
    [[["HTTP_PROXY", "https://tls.test:443"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "socks5://k.test:1080"]], {}, "http://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "socks=k.test:1080"}, "http://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "socks=k.test:1080"}, "https://a.test/"],
    [[["HTTPS_PROXY", "http:/x"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "http:/x"], ["NO_PROXY", "*"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "http://p.test:abc"]], {}, "https://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": ""}, "https://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": ""}, "http://a.test/"],
    [[["HTTPS_PROXY", "http://p.test"]], {}, "https://a.test/"],
    [[["HTTP_PROXY", "http://p.test"]], {}, "http://a.test/"],
    [[["HTTPS_PROXY", "http://p.test:3128"], ["NO_PROXY", "*"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "http://p.test:3128"], ["NO_PROXY", ".test"]], {}, "https://A.TEST/"],
    [[["HTTPS_PROXY", "http://p.test:3128"], ["NO_PROXY", "a.test"]], {}, "https://a%2Etest/"],
    [[["REQUEST_METHOD", "GET"], ["HTTP_PROXY", "http://env.test:1"]], PROXY_ON, "http://a.test/"],
    [[["HTTPS_PROXY", "http://user@p.test:3128"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "http://user:@p.test:3128"]], {}, "https://a.test/"],
    [[["HTTP_PROXY", "http://:pw@p.test:3128"]], {}, "http://a.test/"],
    [[["HTTPS_PROXY", "http://[::1]:3128"]], {}, "https://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;https=s.test:2"}, "http://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;https=s.test:2"}, "https://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "HTTP=h.test:1"}, "http://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "http=https://h.test:443"}, "http://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "http=h.test:1;HTTP=h2.test:2"}, "http://a.test/"],
    [[["HTTPS_PROXY", "http://p.test:3128"]], {}, "https://user:pw@a.test/x"],
    [[["HTTPS_PROXY", "http://p.test:3128"]], {}, "https://a.test:abc/"],
    [[["HTTPS_PROXY", "p.test:3128"]], {}, "https://a.test/"], [[["HTTP_PROXY", "p.test:3128"]], {}, "http://a.test/"],
    [[["https_proxy", "http://p.test:3128"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "socks5://k.test:1080"]], {}, "https://a.test/"],
    [[["HTTP_PROXY", "ftp://f.test:21"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "http://p.test:70000"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "http://p%2Etest:3128"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "http://p test:3128"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "http://u%3A:p%40@p.test:3128"]], {}, "http://a.test/"]]
# (the variables a test gives a process of its own, in the order Windows gives a process its variables: sorted, case
# ignored; with Windows' proxy on, which counts only while the environment names no proxy at all)
PROCESS_WINDOWS = {"ProxyEnable": 1, "ProxyServer": "w.test:8080"}
PROCESS = [
    [["ALL_PROXY", "http://a.test:1"]], [["NO_PROXY", "a.test"]], [["NPM_CONFIG_PROXY", "http://n.test:1"]],
    [["Npm_Config_Https_Proxy", "http://n.test:2"]], [["HTTP_PROXY", "http://h.test:1"], ["REQUEST_METHOD", "GET"]],
    [["HTTPS_PROXY", "http://s.test:2"], ["HTTP_PROXY", "http://h.test:1"], ["request_method", "GET"]],
    [["all_proxy", "socks5://k.test:1080"], ["GIT_PROXY_COMMAND", "x"], ["no_proxy", "*"], ["X_PROXY", ""]]]
# (an https address through a proxy whose address starts "https://", and the other pairs beside it)
TUNNELS = [
    [[["HTTPS_PROXY", "https://tls.test:443"]], {}, "https://a.test/"],
    [[["HTTPS_PROXY", "https://tls.test"]], {}, "https://a.test:8443/x"],
    [[["HTTPS_PROXY", "https://u:p%40ss@tls.test:3129"]], {}, "https://a.test/"],
    [[], {"ProxyEnable": 1, "ProxyServer": "https=https://s.test:443"}, "https://a.test/"],
    [[["HTTPS_PROXY", "http://p.test:3128"]], {}, "https://a.test/"],
    [[["HTTP_PROXY", "https://tls.test:443"]], {}, "http://a.test/"],
    [[["HTTP_PROXY", "http://p.test:3128"]], {}, "http://a.test/"]]
INTERNET_SETTINGS = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings"


class _StandInWinreg:
    """winreg as getproxies_registry and proxy_bypass_registry ask it, answering for this user's Internet Settings
    from `values` ({name: value}; one left out is missing): the PC's own registry is never read."""

    HKEY_CURRENT_USER = object()

    def __init__(self, values):
        self.values = values

    def OpenKey(self, key, sub_key):  # noqa: N802 - (winreg's names)
        if key is not self.HKEY_CURRENT_USER or sub_key != INTERNET_SETTINGS:
            raise FileNotFoundError(2, "The system cannot find the file specified")
        return self

    def QueryValueEx(self, key, name):  # noqa: N802
        if name not in self.values:
            raise FileNotFoundError(2, "The system cannot find the file specified")
        value = self.values[name]
        return value, 4 if isinstance(value, int) else 1  # (REG_DWORD, else REG_SZ)

    def Close(self):  # noqa: N802
        pass


@contextlib.contextmanager
def proxy_settings(variables=(), registry=None):
    """Inside the block urllib sees these environment variables ([name, value], kept as Python keeps Windows' own:
    names in upper case, a name met twice with its last value) and these Internet Settings values, nothing of the
    PC's. Only Python's view is stood in for: the process's own variables stay as they are."""
    real_environ, real_winreg = os.environ, sys.modules.get("winreg")
    data = {}
    for name, value in variables:
        data[real_environ.encodekey(name)] = value
    os.environ = os._Environ(data, real_environ.encodekey, real_environ.decodekey,  # noqa: B003 - (see above)
                             real_environ.encodevalue, real_environ.decodevalue)
    sys.modules["winreg"] = _StandInWinreg(registry or {})
    try:
        yield
    finally:
        os.environ = real_environ  # noqa: B003 - (Python's own view back)
        if real_winreg is None:
            sys.modules.pop("winreg", None)
        else:
            sys.modules["winreg"] = real_winreg


class _Captured(Exception):  # noqa: N818 - (no error: where the request would have been sent)
    """What 1.7.17's opener was about to send: raised in place of the connection."""


def _capturing(connection):
    class Capturing(connection):
        def request(self, method, url, body=None, headers=None, *, encode_chunked=False):
            tunnel = self._tunnel_host is not None
            auth = (self._tunnel_headers if tunnel else headers or {}).get("Proxy-Authorization")
            # (the port Windows connects to: a lookup of this PC's own number, no name looked up, nothing sent)
            connect = socket.getaddrinfo("127.0.0.1", self.port, 0, socket.SOCK_STREAM)[0][4][1]
            raise _Captured({"tls": isinstance(self, http.client.HTTPSConnection), "host": self.host, "port": self.port,
                             "connect": connect, "tunnel": [self._tunnel_host, self._tunnel_port] if tunnel else None,
                             "auth": base64.b64decode(auth.split(" ", 1)[1]).decode() if auth else None})
    return Capturing


_CAPTURE_HTTP, _CAPTURE_HTTPS = _capturing(http.client.HTTPConnection), _capturing(http.client.HTTPSConnection)
_NO_CERTIFICATES = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)  # (nothing is sent: no certificates are needed)


class _SendHTTP(urllib.request.HTTPHandler):
    def http_open(self, req):
        return self.do_open(_CAPTURE_HTTP, req)


class _SendHTTPS(urllib.request.HTTPSHandler):
    def https_open(self, req):
        return self.do_open(_CAPTURE_HTTPS, req, context=_NO_CERTIFICATES)


def opener_as_the_apps(databases, connections=None):
    """databases._OPENER's handlers made again (its ProxyHandler takes the proxies of this moment, as the app's took
    them as it started), the connection itself stood in for (`connections`: the HTTP handlers' stand-ins, else the ones
    that stop where they would connect): nothing is sent."""
    if "urllib.request.ProxyHandler()" not in inspect.getsource(databases):
        raise SystemExit("databases.py makes its opener without urllib's ProxyHandler(): nothing recorded")
    # (an opener leaves out a handler with nothing to handle, as the copy's ProxyHandler of no proxies: put back)
    kinds = [urllib.request.ProxyHandler]
    kinds += [type(h) for h in databases._OPENER.handlers if type(h) is not urllib.request.ProxyHandler]
    if not {urllib.request.HTTPHandler, urllib.request.HTTPSHandler} <= set(kinds):
        raise SystemExit(f"databases._OPENER has {kinds}, not urllib's HTTP handlers: nothing recorded")
    stand_ins = connections or {urllib.request.HTTPHandler: _SendHTTP, urllib.request.HTTPSHandler: _SendHTTPS}
    opener = urllib.request.OpenerDirector()
    for kind in kinds:
        opener.add_handler(stand_ins.get(kind, kind)())
    return opener


def route(databases, variables, registry, url):
    """Where 1.7.17's opener would have connected for this address under these settings: {"direct": true}, the
    connection through the proxy (TLS or not, host, port, the port Windows connects to, the CONNECT tunnel, the
    user:password sent), or the error that stopped it."""
    with proxy_settings(variables, registry):
        req = urllib.request.Request(url, headers={"User-Agent": databases.UA})
        try:
            opener_as_the_apps(databases).open(req, timeout=20)
        except _Captured as sent:
            return sent.args[0] if req._tunnel_host or req.has_proxy() else {"direct": True}
        except Exception as e:  # noqa: BLE001 - (every error is recorded, by its type and words)
            return {"raises": type(e).__name__, "words": str(e)}
    raise SystemExit(f"{url}: the opener neither sent it nor stopped: nothing recorded")


class _WireSocket:
    """A connection's socket stood in for: what is done on it is noted, nothing is sent. A CONNECT is answered as a
    proxy answers it when it agrees; the request itself ends the noting."""

    def __init__(self, steps):
        self.steps = steps
        self.answer = b""

    def sendall(self, data):
        first = bytes(data).split(b"\r\n", 1)[0].decode("latin-1")
        if not first.startswith("CONNECT "):
            raise _Captured(self.steps)
        self.steps.append(f"send {first}")
        self.answer = b"HTTP/1.1 200 Connection established\r\n\r\n"

    def makefile(self, *args, **kwargs):
        return io.BytesIO(self.answer)

    def setsockopt(self, *args):
        pass

    def close(self):
        pass


class _WireContext:
    """An SSL context stood in for: TLS on the connection noted, with the name of the host it is for."""

    def wrap_socket(self, sock, server_hostname=None, **kwargs):
        sock.steps.append(f"tls {server_hostname}")
        return sock


def _on_the_wire(connection):
    class OnTheWire(connection):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **kwargs)
            self.steps = []
            self._create_connection = self._made

        def _made(self, address, *args, **kwargs):
            self.steps.append(f"tcp {address[0]}:{address[1]}")
            return _WireSocket(self.steps)
    return OnTheWire


_WIRE_HTTP, _WIRE_HTTPS = _on_the_wire(http.client.HTTPConnection), _on_the_wire(http.client.HTTPSConnection)


class _WireHTTP(urllib.request.HTTPHandler):
    def http_open(self, req):
        return self.do_open(_WIRE_HTTP, req)


class _WireHTTPS(urllib.request.HTTPSHandler):
    def https_open(self, req):
        return self.do_open(_WIRE_HTTPS, req, context=_WireContext())


def on_the_wire(databases, variables, registry, url):
    """What 1.7.17's opener did on the connection for this address under these settings, step by step up to the
    request itself: the connection ("tcp host:port"), TLS on it and for which host ("tls host"), and what it sent
    before the request ("send CONNECT host:port HTTP/1.1"). Nothing is sent."""
    wire = {urllib.request.HTTPHandler: _WireHTTP, urllib.request.HTTPSHandler: _WireHTTPS}
    with proxy_settings(variables, registry):
        req = urllib.request.Request(url, headers={"User-Agent": databases.UA})
        try:
            opener_as_the_apps(databases, wire).open(req, timeout=20)
        except _Captured as sent:
            return sent.args[0]
    raise SystemExit(f"{url}: the opener neither sent it nor stopped: nothing recorded")


def process_proxies(variables):
    """The proxies 1.7.17's opener took (getproxies) in a process with these variables and PROCESS_WINDOWS."""
    with proxy_settings(variables, PROCESS_WINDOWS):
        return [list(p) for p in urllib.request.getproxies().items()]


def host_port(text, default):
    """http.client's _get_hostport, and the port Windows connects to for it."""
    host, port = http.client.HTTPConnection._get_hostport(types.SimpleNamespace(default_port=default), text, None)
    return [host, port, socket.getaddrinfo("127.0.0.1", port, 0, socket.SOCK_STREAM)[0][4][1]]


def record_proxy(databases):
    """urllib's own functions over the tables above, and whole requests through databases._OPENER's handlers."""
    out = {"environment": [], "registry": [], "bypass registry": []}
    for variables in ENVIRONMENTS:
        with proxy_settings(variables):
            out["environment"].append([variables, [list(p) for p in urllib.request.getproxies_environment().items()]])
    for values in REGISTRIES:
        with proxy_settings((), values):
            out["registry"].append([values, [list(p) for p in urllib.request.getproxies_registry().items()]])
    for host, values in BYPASS_REGISTRY:
        with proxy_settings((), values):
            out["bypass registry"].append([host, values, urllib.request.proxy_bypass_registry(host)])
    out["bypass environment"] = [
        [host, no, urllib.request.proxy_bypass_environment(host, {} if no is None else {"no": no})]
        for host, no in BYPASS_ENVIRONMENT]
    out["override"] = [[h, o, urllib.request._proxy_bypass_winreg_override(h, o)] for h, o in OVERRIDES]
    out["fnmatch"] = [[name, pattern, fnmatch.fnmatch(name, pattern)] for name, pattern in GLOBS]
    out["parse"] = [[p, attempt(lambda p=p: list(urllib.request._parse_proxy(p)))] for p in PROXY_URLS]
    out["unquote"] = [[t, urllib.parse.unquote(t)] for t in UNQUOTES]
    out["host port"] = [[t, d, attempt(lambda t=t, d=d: host_port(t, d))] for t, d in HOST_PORTS]
    out["routes"] = [[v, r, u, route(databases, v, r, u)] for v, r, u in ROUTES]
    out["process"] = [[v, PROCESS_WINDOWS, process_proxies(v)] for v in PROCESS]
    out["tunnels"] = [[v, r, u, on_the_wire(databases, v, r, u)] for v, r, u in TUNNELS]
    return out


# ---------------------------------------------------------------- the lists: saved answers

PAGE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>A graph database</title>
<script src="https://cdn.example/d3.min.js"></script>
<SCRIPT type="text/javascript" src='config.js'></SCRIPT>
<script src="graph.js"></script>
</head>
<body><div id="graph"></div></body>
</html>
"""
CONFIG = """// Configuration options
const init_phones = ["Harman IE 2019v2 Target", "Truthear Gate"],// Which graphs to show on load
      // PHONE_BOOK = "old_phone_book.json",          (the template's commented-out line)
      DIR = "data/",                                  // Directory where graph files are stored
      default_channels = ["L","R", 'C'],              // Which channels to display
      default_normalization = "dB",
      num_samples = 5,
      PHONE_BOOK = "phone_book.json",
      note = "a // in a string, and /* this */ too",
      watermark_text = 'it\\'s "quoted"';

/* targets = [ { type: "Never", files: ["Read"] } ]; */
const targets = [
    { type:"\\u0394",       files:["\\u0394 10dB", "IEF Comp"] },
    { type:"Reference",  files:['Harman IE 2019v2', "Diffuse Field",] },  // a comma before the bracket
    { type:"Preference", files:["Antdroid", "Banbeu", /* "Old", */ "HBB", `Back tick`] },
    // { type:"Commented", files:["Gone"] },
    { type:'', files:["No type"] },
    { files:["Untyped"] },
    { type:"Emoji \\ud83d\\ude00", files:["Smile \\ud83d\\ude00"] },
];
"""
BOOK = [
    {"name": "Truthear", "phones": [
        "Gate",
        {"name": "Zero", "file": ["Zero Red", "Zero Blue"], "suffix": ["(red)", "(blue)"]},
        {"name": "Hexa", "file": "Truthear Hexa", "samples": 3},
        {"name": "Truthear Nova", "file": "Nova"}]},
    {"name": "Moondrop", "phones": [
        {"name": "Aria", "file": ["Aria 2021", "Aria 2023"], "prefix": "Aria"},
        {"name": ["Chu II", "Chu 2"], "file": "Chu II"},
        {"name": "Blessing 3", "sufix": "(stock)", "file": ["B3"]},
        {"name": "Aria", "file": "Aria Snow"},
        {"name": "Aria", "file": "Aria Snow 2"}]},
    {"name": "7Hz", "phones": [
        {"name": "Timeless", "file": "Timeless", "hptfs": [{"suffix": "Seating", "files": ["Timeless S1", "Timeless S2"]}]},
        {"name": "7Hz Zero", "file": "Zero 7Hz", "variants": [{"suffix": "(foam)", "file": "Zero 7Hz Foam",
                                                                "samples": {"count": 4}}]},
        {"name": "Salnotes", "samples": 100000000}]},
    {"name": "\u00dcnique \u03a9udio", "phones": [{"name": "\u03a4\u03b1\u03c5 \u20ac", "file": "Tau"}]},
    {"name": None, "phones": "nope"},
    5,
    {"name": "Good", "phones": ["One", {"name": ["Two"], "samples": 10 ** 8}]},
]
MODERN_PAGE = '<html><head><script type="module" src="./config.js?v=3"></script></head><body></body></html>'
MODERN_CONFIG = """const CONFIG = {
  // the folders
  PATH: {
    PHONE_MEASUREMENT: "./data/phones",
    TARGET_MEASUREMENT: "./data/target/",
    PHONE_BOOK: "./data/phone_book.json",
  },
  INITIAL_PHONES: ["Sennheiser HD600"],
  TARGET_MANIFEST: {
    default: [
      { type: "Harman", files: ["Harman OE 2018", "Harman AE/OE 2013"] },
      { type: "Diffuse Field", files: ['ISO 11904-2 DF', "Kemar DF"] },
    ],
    i18n: { ko: [ { type: "\ud558\ub9cc", files: [] } ] },
  },
};
"""
MODERN_BOOK = [
    {"name": "Sennheiser", "phones": [
        {"name": "HD600", "file": "HD600", "hptfs": [{"suffix": "(seated)", "files": ["HD600 S1", "HD600 S2", "HD600 S3"]}]},
        {"name": "HD650", "variants": [{"suffix": "(new pads)", "file": "HD650 new", "samples": {"count": 3}},
                                       {"suffix": "(old pads)", "samples": {"files": ["HD650 old A", "HD650 old B"]}}]},
        {"name": "HD800 S", "file": "HD800S", "variants": [{"suffix": "Same file", "file": "HD800S"}]}]},
]
AUTOEQ_TREES = "https://api.github.com/repos/jaakkopasanen/AutoEq/git/trees/"


def saved_answers():
    """{address: ("page", text, final address) or ("error", kind, words)}: the hand-made answers."""
    s = {}

    def page(url, text, final=None):
        s[url] = ("page", text, final or url)

    def error(url, kind, words):
        s[url] = ("error", kind, words)
    page("https://crin.test/", PAGE)
    page("https://crin.test/config.js", CONFIG)
    # (PHONE_BOOK is read relative to the page, not to DIR)
    page("https://crin.test/phone_book.json", json.dumps(BOOK))
    # (a page that moved by a meta refresh, then its graph's own config in a folder)
    page("https://moved.test/", '<html><head><META HTTP-EQUIV="Refresh" content="0; URL=https://crin2.test/iems/">'
         "</head></html>")
    page("https://crin2.test/iems/", '<script src="assets/js/config.js"></script>')
    page("https://crin2.test/iems/assets/js/config.js", 'DIR = "../data_iems/"; PHONE_BOOK = "/books/iems.json";'
         ' default_channels = []; targets = [{type: "Only", files: ["One"]}];')
    page("https://crin2.test/books/iems.json", json.dumps([{"name": "Brand", "phones": ["Model"]}]))
    page("https://modern.test/", MODERN_PAGE)
    page("https://modern.test/config.js?v=3", MODERN_CONFIG)
    page("https://modern.test/data/phone_book.json", json.dumps(MODERN_BOOK))
    page("https://plain.test/", "<html><body><p>No graph here</p><script src='app.js'></script></body></html>")
    error("https://down.test/", "status", 404)
    page("https://nobook.test/", PAGE)
    page("https://nobook.test/config.js", 'DIR = "data/";')
    error("https://nobook.test/data/phone_book.json", "status", 403)
    page("https://badbook.test/", PAGE)
    page("https://badbook.test/config.js", 'DIR = "data/";')
    page("https://badbook.test/data/phone_book.json", '[{"name": "A", "phones": ["B"]},\n {"name": "C" "phones": []}]')
    page("https://oddbook.test/", PAGE)
    page("https://oddbook.test/config.js", 'DIR = "data/";')
    page("https://oddbook.test/data/phone_book.json",
         json.dumps([None, "x", {"name": None, "phones": "nope"}, {"name": 5, "phones": [{"name": None, "file": "F"}]},
                     {"name": "Good", "phones": ["One", {"name": ["Two"], "samples": 10 ** 8}]}]))
    page("https://hptfs.test/", PAGE)
    page("https://hptfs.test/config.js", 'DIR = "data/";')
    page("https://hptfs.test/data/phone_book.json", json.dumps([{"name": "B", "phones": [{"name": "M", "hptfs": {"a": 1}}]}]))
    page("https://query.test/iems/?lang=en", '<script src="config.js"></script>')
    page("https://query.test/iems/config.js", 'DIR = "data/"; targets = [{type: "T", files: ["Harman, 2019", "Plain"]}];')
    page("https://query.test/iems/data/phone_book.json", json.dumps([{"name": "Brand", "phones": ["Gate", "Two, Three"]}]))
    error("https://offline.test/", "offline", None)
    error("https://slow.test/", "words", "the site took over 90 s to send the file")
    # (squig.link's list)
    page("https://squig.link/squigsites.json", json.dumps([
        {"username": "superreview", "name": "Super* Review", "urlType": "root",
         "dbs": [{"type": "IEMs", "folder": "/"}, {"type": "Headphones", "folder": "/headphones/"}]},
        {"username": "precog", "name": "Precogvision", "urlType": "subdomain", "dbs": [{"type": "IEMs", "folder": "/"}]},
        {"username": "earphonesarchive", "name": "Earphones Archive", "urlType": "subdomain",
         "dbs": [{"type": "IEMs", "folder": "/"}, {"type": "5128", "folder": "/5128/"}]},
        {"username": "hangout", "name": "Hangout.Audio", "urlType": "altDomain", "altDomain": "https://graph.hangout.audio",
         "dbs": [{"type": "5128", "folder": "/iem/5128/"}]},
        {"username": "labuser", "name": "Lab User", "urlType": "lab", "dbs": [{"type": "Earbuds", "folder": ""}]},
        {"username": "newone", "urlType": "subdomain", "dbs": [{"type": "Headphones", "folder": "/hp/"}]},
        {"username": "\u00fc", "name": "\u00dcn\u00ef", "urlType": "subdomain", "dbs": [{"type": "Other", "folder": "/x/"}]},
        {"username": "", "urlType": "subdomain", "dbs": [{"type": "IEMs"}]},
        {"urlType": "root", "name": "No user", "dbs": [{"type": "IEMs", "folder": "/x/"}]},
        {"username": "f", "urlType": "altDomain", "altDomain": "file:///C:/", "dbs": [{"folder": "/"}]},
        {"username": "j", "urlType": "altDomain", "altDomain": None, "dbs": "nope"},
        "x", None]))
    return s


# (AutoEq's answers: each case serves its own set over AUTOEQ_TREES)
AUTOEQ_ROOT = {"tree": [{"path": "measurements", "sha": "m1", "type": "tree"}, {"path": "targets", "sha": "t1", "type": "tree"},
                        {"path": "README.md", "sha": "r", "type": "blob"}]}
AUTOEQ_MEASUREMENTS = {"truncated": False, "tree": [
    {"path": "oratory1990", "type": "tree", "sha": "o"},
    {"path": "oratory1990/data/over-ear/Sennheiser HD 600.csv", "type": "blob", "sha": "a"},
    {"path": "oratory1990/data/in-ear/Truthear Gate.CSV", "type": "blob", "sha": "b"},
    {"path": "Crinacle/data/earbud/Apple EarPods.csv", "type": "blob", "sha": "c"},
    {"path": "Rtings/Fl\u00fcgel \u00e9 \u20ac.csv", "type": "blob", "sha": "d"},
    {"path": "Rtings/data/over-ear/.csv", "type": "blob", "sha": "e"},
    {"path": "x/../evil.csv", "type": "blob", "sha": "f"},
    {"path": "y//z.csv", "type": "blob", "sha": "g"},
    {"path": "src/README.md", "type": "blob", "sha": "h"},
    {"path": "a/b/c/d/name.with.dots.csv", "type": "blob", "sha": "i"}]}
AUTOEQ_TARGETS_CUT = {"truncated": True, "tree": []}
AUTOEQ_TARGETS = {"tree": [{"path": "Harman over-ear 2018.csv", "type": "blob", "sha": "t2"},
                           {"path": "sub", "type": "tree", "sha": "s1"}]}
AUTOEQ_SUB = {"truncated": False, "tree": [{"path": "Diffuse field 5128 -1dB per octave.csv", "type": "blob"}]}


def autoeq_cases():
    full = {AUTOEQ_TREES + "master": AUTOEQ_ROOT, AUTOEQ_TREES + "m1?recursive=1": AUTOEQ_MEASUREMENTS,
            AUTOEQ_TREES + "t1?recursive=1": AUTOEQ_TARGETS_CUT, AUTOEQ_TREES + "t1": AUTOEQ_TARGETS,
            AUTOEQ_TREES + "s1?recursive=1": AUTOEQ_SUB}
    texts = lambda d: {k: json.dumps(v) for k, v in d.items()}
    cases = [("the whole tree", texts(full))]
    for answer in ("[]", '{"tree": 5}', '{"tree": [{"path": "measurements"}]}', "not json", '{"tree": "abc"}',
                   '{"tree": [{"path": ["x"], "sha": "m"}]}', '{"tree": [{"path": "targets", "sha": "t"}]}', "5",
                   '{"tree": {"measurements": 1}}'):
        cases.append((f"root {answer}", {AUTOEQ_TREES + "master": answer}))
    stops = dict(texts(full))
    stops[AUTOEQ_TREES + "m1?recursive=1"] = "[1, 2]"
    cases.append(("a folder's answer of another form", stops))
    no_type = dict(texts(full))
    no_type[AUTOEQ_TREES + "m1?recursive=1"] = json.dumps({"tree": [{"path": "a.csv"}]})
    cases.append(("an entry without its type", no_type))
    number_path = dict(texts(full))
    number_path[AUTOEQ_TREES + "m1?recursive=1"] = json.dumps({"tree": [{"path": 5, "type": "blob"}]})
    cases.append(("a path that is a number", number_path))
    sha_number = dict(texts(full))
    sha_number[AUTOEQ_TREES + "master"] = json.dumps({"tree": [{"path": "measurements", "sha": 5}, {"path": "targets", "sha": "t1"}]})
    cases.append(("a folder's id that is a number", sha_number))
    # (the test's: names that try to leave the repository's folder)
    cases.append(("names that leave the folder", {
        AUTOEQ_TREES + "master": json.dumps({"tree": [{"path": "measurements", "sha": "m"}, {"path": "targets", "sha": "t"}]}),
        AUTOEQ_TREES + "m?recursive=1": json.dumps({"tree": [{"path": "../../../x/evil.csv", "type": "blob"},
                                                             {"path": "src/in-ear/A.csv", "type": "blob"},
                                                             {"path": "//evil.example/b.csv", "type": "blob"}]}),
        AUTOEQ_TREES + "t?recursive=1": json.dumps({"tree": []})}))
    return cases


# ---------------------------------------------------------------- the lists: inputs read by the app's own functions

PHONES = [
    "X1", {"name": "Maxwell", "file": ["M (EQ A)", "M (EQ B)"], "prefix": "M", "samples": 3},
    {"name": "R50x", "hptfs": [{"suffix": "", "files": ["R Center", "R Front"]}]},
    {"name": "Y", "file": ["Y a"], "suffix": ["(a)"], "variants": [{"suffix": "(a)", "file": "Y a", "samples": {"count": 4}}]},
    {"name": ["Two"], "samples": 10 ** 8}, {"name": None, "file": "F"}, {"name": 5}, {"name": 5.5}, {"name": True},
    {"name": [], "file": "E"}, {"name": [None]}, {"name": [["x", 1]]}, {"name": {"a": 1}}, {"name": ""}, {}, None, 7, [1],
    {"name": "S", "samples": True}, {"name": "S", "samples": -3}, {"name": "S", "samples": "3"}, {"name": "S", "samples": 2.5},
    {"name": "S", "samples": 10 ** 30}, {"name": "P", "file": ["P one", "p two", "Ponly", "P"], "prefix": "p"},
    {"name": "Pi", "file": ["\u0130ki", "\u0131ki", "iki"], "prefix": "iki"}, {"name": "Ps", "file": ["\u017fet"], "prefix": "s"},
    {"name": "Pr", "file": ["(x) y"], "prefix": "(x)"}, {"name": "Pu", "file": ["\u00c4rger a"], "prefix": "\u00e4rger"},
    {"name": "Pn", "file": ["a"], "prefix": 5}, {"name": "Pl", "file": ["a"], "prefix": ["a"]},
    {"name": "Su", "file": ["a", "b", "c"], "suffix": ["", None, "z"]}, {"name": "Su", "file": ["a"], "suffix": [5]},
    {"name": "Su", "file": ["a"], "suffix": 5}, {"name": "Su", "file": ["a", "b"], "suffix": {"k1": 1, "k2": 2}},
    {"name": "Su", "file": ["a", "b"], "Suffix": "(x)"}, {"name": "Su", "file": ["a", "b"], "sufix": ["(1)"], "suffix": ["(2)"]},
    {"name": "F", "file": [1, None, 2.5, ["x"]]}, {"name": "F", "file": 5}, {"name": "F", "file": {"x": 1}},
    {"name": "H", "hptfs": {"a": 1}}, {"name": "H", "hptfs": "ab", "variants": "cd"}, {"name": "H", "hptfs": "ab"},
    {"name": "H", "hptfs": [], "variants": "cd"}, {"name": "H", "hptfs": 3, "variants": 4}, {"name": "H", "hptfs": 3, "variants": 4.5},
    {"name": "H", "hptfs": True, "variants": True}, {"name": "H", "hptfs": [{"x": 1}], "variants": {"a": 1}},
    {"name": "H", "hptfs": {"a": 1}, "variants": "x"}, {"name": "H", "hptfs": 3, "variants": "x"},
    {"name": "V", "file": "V", "variants": [{"suffix": 5, "file": 7, "samples": {"count": 25}}, {"samples": {"count": True}},
                                           {"files": [], "samples": {"files": ["s1"]}}, {"files": ["f1"] * 30},
                                           {"file": "", "files": ["g1"]}, {"file": "x", "files": ["g2"]}, 5, "s"]},
    {"name": "V", "variants": [{"suffix": "a", "samples": 10 ** 30}, {"suffix": "b", "samples": {"count": -10 ** 30}}]},
    {"name": "W", "file": ["p\u3000\x1cx", "p\u200bx", "P \t"], "prefix": "p"},
]
# (re.IGNORECASE as the app took a prefix off its files' names, letter by letter: Python's own case rules, the lower
# cases it counts as one letter (re._casefix) and characters with no case; each prefix against every letter)
CASE_LETTERS = ["i", "I", "\u0130", "\u0131", "s", "S", "\u017f", "k", "\u212a", "\u00e5", "\u00c5", "\u212b", "\u00df",
                "\u1e9e", "\u03c3", "\u03c2", "\u03a3", "\u0345", "\u03b9", "\u0399", "\u1fbe", "\u03b8", "\u03d1",
                "\u03f4", "\u00b5", "\u03bc", "\u0442", "\u1c84", "\u01c5", "\u0149", "\u10d0", "\u1c90", "\ufb05",
                "\ufb06", "1", "-"]
PHONES += [{"name": "C", "file": [t + "x" for t in CASE_LETTERS], "prefix": p} for p in CASE_LETTERS]
JS = ['[{type: "A", files: ["x", \'y\', `z`,]}, ]', "{a: 1, 'b': [1, 2,], $c_1: true, d : null}",
      '["\\u00e9\\u0041\\n\\t\\x41", "\\q", "\\\\", "\\ud83d\\ude00", "\\ud83d", "\\ude00 x", "\\u12"]',
      '[1, /* c */ 2, // d\n 3]', '[a\u00e9b: 1, \u00e9t\u00e9: 2]', '["a, ]" , ]', '[ "unterminated', "[1e5, -2, .5, x2y]",
      '{k\u3000: 1}', '["tab\there"]', '[`multi\nline`]', '{"a":1,\n}']
STRIP = ["a // c\nb", "a /* c */ b", "'//' \"/*\" `x//y`", "unterminated 'str", "a /* never closed", "x\\'y 'z\\'w'",
         "end with \\", "'esc\\", "\u00e9 // \u00e9\n\u00e9"]
BRACKETS = [("[1, [2], {3}]x", 0), ("{a: '}', b: \"]\"}", 0), ("[unclosed", 0), ("x[1]", 1), ("[`]`, ']']", 0),
            ("[}", 0), ("['\u00e9]", 0)]
TARGETS_RAW = [[{"type": None, "files": ["A", 5, None]}, {"type": 5, "files": "B"}, {"type": "T", "files": ["C"], "d": [[[]]]},
                "x", None], None, "str", {"type": "x"}, [{"type": "", "files": []}], [{"files": None}]]
JSON_TEXTS = ["", "x", "[1, 2", '{"a" 1}', '{"a": 1,}', "[1,]", '"abc', '"a\x01"', "[1] x", "\n\n  [1}", "\ufeff[]",
              '{"a": "\u00e9\n', '["\\x"]', '["\\u12"]', "\u00e9\u00e9 [", "[" * 400 + "]" * 400, "{" * 600]
NAMES = ["Harman IE 2019", "Harman over-ear 2018", "HD600", "Tie T3", "In-Ear", "IEMs", "iems", "IEM2", "my iem", "x-ie-y",
         "IE", "ie\u00b2", "\u0130EM", "\u0131em", "IEM\u017f", "headphones", "HP", "hp9", "oe", "O E", "on-ear", "over-ear",
         "Earbuds", "EARBUD", "", "iem\u0301", "x\u203fie", "\u00e9ie", "ie_", "_ie", "ie-", "(hp)", "OE2", "iem s", "iems\u00b2"]
DIRECTORY_URL = "https://squig.link/squigsites.json"


def site_dict(s):
    """A database as the fixture gives it (its rig as a list)."""
    d = dict(s)
    if "rig" in d:
        d["rig"] = list(d["rig"])
    return d


def entry_out(it):
    """An entry of the lists in use, as the fixture gives it (every part the Rust Entry has)."""
    return {"id": it["id"], "h": it.get("h"), "kind": it["kind"], "name": it["name"], "sub": it.get("sub"),
            "tag": it.get("tag"), "ref": it.get("ref"), "link": it.get("link"), "site": it["site"],
            "site_url": it["site_url"], "dup": bool(it.get("dup")), "form": it.get("form")}


class Recording:
    """The copy's databases module with its stand-in for the internet and its own folder for the lists' files."""

    def __init__(self, app):
        from eq import databases
        import net
        import textfile
        from_copy(app, databases, net, textfile)
        self.app, self.db, self.net = app, databases, net
        self.saved = saved_answers()
        self.serving = {}
        databases._get = self.stand_in
        self.folder = os.path.join(app.base, "lists")
        os.makedirs(self.folder)
        databases.CACHE_PATH = os.path.join(self.folder, "databases.json")
        databases.DIRECTORY_PATH = os.path.join(self.folder, "squigsites.json")
        databases.LIST_ONLY_PATH = os.path.join(self.folder, "list_only.json")

    def stand_in(self, url, timeout=20, limit=20_000_000, total=90):
        a = self.serving.get(url)
        if a is None:
            raise OSError("no internet in the tests")
        if a[0] == "page":
            return a[1], a[2]
        if a[1] == "status":
            raise urllib.error.HTTPError(url, a[2], {403: "Forbidden", 404: "Not Found"}[a[2]], None, None)
        if a[1] == "offline":
            raise self.net.Offline("Offline. Untick Offline in Settings to download.")
        raise OSError(a[2])

    def reset(self, squigsites=True):
        """The module's memory as at a start, and the lists' files of the tests (squig.link's list with them)."""
        db = self.db
        for name in ("databases.json", "squigsites.json", "list_only.json"):
            path = os.path.join(self.folder, name)
            if os.path.exists(path):
                os.remove(path)
        if squigsites:
            shutil.copyfile(os.path.join(self.app.source, "tests", "fixtures", "db", "squigsites.json"), db.DIRECTORY_PATH)
        db._state.clear()
        db._state.update(loading=False, sites=[], items=[], updated=None, changes=0)
        db._by_id.clear()
        db._confs.clear()
        db._extra_sites.clear()
        db._found_in.clear()
        db._dir_failed["at"] = 0.0
        db._dir_sites.clear()
        db._dir_sites.update(mtime=None, sites=[], by_url={})
        db._marks.update(path=None, sites={})
        self.serving.clear()
        self.serving.update(self.saved)

    @staticmethod
    def read(path):
        if not os.path.exists(path):
            return None
        with open(path, "rb") as fh:
            return fh.read().decode("utf-8")

    def answers_json(self):
        out = {}
        for url, a in self.saved.items():
            if a[0] == "page":
                out[url] = {"text": a[1], "url": a[2]}
            elif a[1] == "status":
                out[url] = {"status": a[2], "words": f"HTTP Error {a[2]}: " + {403: "Forbidden", 404: "Not Found"}[a[2]]}
            elif a[1] == "offline":
                out[url] = {"offline": True, "words": "Offline. Untick Offline in Settings to download."}
            else:
                out[url] = {"words": a[2]}
        return out

    def parts(self, out):
        """Each part of the reading, on its own."""
        db = self.db
        self.reset()
        graph_urls = ["https://crin.test/", "https://moved.test/", "https://modern.test/", "https://plain.test/",
                      "https://down.test/", "https://nobook.test/", "https://badbook.test/", "https://oddbook.test/",
                      "https://hptfs.test/", "https://query.test/iems/?lang=en", "https://offline.test/", "https://slow.test/"]
        out["configs"] = [[u, attempt(lambda u=u: db._squig_config({"url": u}))] for u in graph_urls]
        out["graph lists"] = []
        for u in graph_urls:
            for browse in (False, True):
                site = {"name": "Site", "short": "S", "url": u, "browse": browse}
                out["graph lists"].append({"site": site, "got": attempt(lambda site=site: list(db._index_squig(site)))})
        out["phone variants"] = [[p, attempt(lambda p=p: [list(v) for v in db._phone_variants(p)])] for p in PHONES]
        out["js"] = [[s, attempt(lambda s=s: db._js_literal_to_json(s)),
                      attempt(lambda s=s: json.loads(db._js_literal_to_json(s)))] for s in JS]
        out["strip"] = [[s, db._strip_comments(s)] for s in STRIP]
        out["bracketed"] = [[s, i, attempt(lambda s=s, i=i: db._bracketed(s, i))] for s, i in BRACKETS]
        out["clean targets"] = [[r, db._clean_targets(r)] for r in TARGETS_RAW]
        out["json errors"] = [[t, attempt(lambda t=t: json.loads(t))] for t in JSON_TEXTS]
        out["autoeq"] = []
        for name, answers in autoeq_cases():
            self.serving.clear()
            self.serving.update({k: ("page", v, k) for k, v in answers.items()})
            got = attempt(lambda: list(db._index_autoeq({"url": db.SITES[0]["url"], "short": "AutoEq"})))
            out["autoeq"].append({"name": name, "saved": answers, "got": got})

    def directory(self, out):
        """squig.link's list: good and odd answers, and the saved list each leaves."""
        db = self.db
        odd = json.dumps([{"urlType": "subdomain", "dbs": [{"type": "iems", "folder": "/"}]},
                          {"username": "good", "urlType": "subdomain", "name": "Good", "dbs": [{"type": None}, {"type": 5}]},
                          "x", None, {"username": "f", "urlType": "altDomain", "altDomain": "file:///C:/", "dbs": [{"folder": "/"}]},
                          {"username": "j", "urlType": "altDomain", "altDomain": None, "dbs": "nope"}])
        out["directory"] = []
        for name, answer in (("the list", self.saved[DIRECTORY_URL]), ("the test's odd entries", ("page", odd, DIRECTORY_URL)),
                             ("no list", ("page", '{"a": 1}', DIRECTORY_URL)), ("not JSON", ("page", "<html>", DIRECTORY_URL)),
                             ("offline", ("error", "offline", None)), ("a failure", ("error", "status", 404))):
            self.reset(squigsites=False)
            self.serving[DIRECTORY_URL] = answer
            got = attempt(lambda: db.directory(refresh=True))
            saved = {"text": answer[1], "url": answer[2]} if answer[0] == "page" else (
                {"offline": True, "words": "Offline. Untick Offline in Settings to download."} if answer[1] == "offline"
                else {"status": 404, "words": "HTTP Error 404: Not Found"})
            out["directory"].append({"name": name, "answer": saved, "got": got, "saved": self.read(db.DIRECTORY_PATH),
                                     "failed": db._dir_failed["at"]})

    def sites(self, out):
        """The databases: the app's, squig.link's (the tests' squigsites.json), added ones, lookups, device types."""
        db = self.db
        self.reset()
        out["tests squigsites"] = self.read(db.DIRECTORY_PATH)
        out["known sites"] = [site_dict(s) for s in db.SITES]
        out["all sites"] = [site_dict(s) for s in db.all_sites()]
        out["groups"] = [list(g) for g in db.GROUPS.items()]
        out["directory saved"] = db.saved_directory()
        cfgs = [{}, {"databases": {"disabled": ["HBB", "AutoEq (GitHub)", "Precogvision"]}},
                {"databases": {"extra": ["https://on.example.org/", "https://off.example.org/", "ftp://x/", "HTTPS://up.test/",
                                         " https://spaced.test/ ", "https://squig.link", "https://aden.squig.link/headphones",
                                         "https://on.example.org/"],
                               "extra_off": ["https://off.example.org"]}},
                {"databases": {"enabled": ["HBB"], "extra": ["https://x.squig.link/a;b/c;d"]}}]
        out["sites for"] = []
        for cfg in cfgs:
            self.reset()
            out["sites for"].append([cfg, attempt(lambda cfg=cfg: [site_dict(s) for s in db.sites_for(cfg)])])
        self.reset()
        urls = ["https://on.example.org/", "https://aden.squig.link/headphones/", "https://precog.squig.link",
                " https://EarphonesArchive.squig.link ", "https://x.test/a;b/c;d/", "https://a.b.c/d/e/", "http://localhost:8080/"]
        out["added"] = [[u, attempt(lambda u=u: site_dict(db.added_site(u)))] for u in urls]
        out["added names"] = attempt(lambda: db.added_names(urls + [urls[0]]))
        finds = ["https://squig.link", "HTTPS://SQUIG.LINK/", "https://aden.squig.link/headphones/", "https://precog.squig.link/",
                 "https://on.example.org", "https://nowhere.test/", "", "https://graph.hangout.audio/iem/5128"]
        out["find"] = [[u, (db.find_site(u) or {}).get("name")] for u in finds]
        out["norm"] = [[u, db.norm_url(u)] for u in finds + [" A/ ", "\u00c4\u0130/", "x//"]]
        out["folders"] = [[n, m, db.folder_name(n, max_len=m)] for n, m in
                          (("Super* Review IEMs", 110), ("A:B/C", 110), ("x" * 200, 110), ("CON", 110), ("x" * 50, 12))]
        out["names"] = [[n, db.name_form(n)] for n in NAMES]
        out["site forms"] = [[site_dict(s), db.site_form(s)] for s in db.all_sites()
                             + [{"name": "Some IEM db", "url": "https://x.test/"}, {"name": "x", "url": "https://x.test/hp/"},
                                {"group": "added", "name": "y", "url": "https://y.test/"}]]
        ae = db.SITES[0]["url"]
        items = [{"kind": "measurement", "name": "HD600", "sub": "oratory1990 \u00b7 over-ear", "site_url": ae},
                 {"kind": "measurement", "name": "X", "sub": "B", "site_url": "https://earphonesarchive.squig.link/headphones/"},
                 {"kind": "target", "name": "Harman IE 2019", "sub": "target", "site_url": ae},
                 {"kind": "target", "name": "Flat", "sub": "target", "site_url": ae},
                 {"kind": "target", "name": "Flat", "sub": "x", "site_url": "https://squig.link/"},
                 {"kind": "measurement", "name": "Some IEM", "sub": "x", "site_url": "https://nowhere.test/"},
                 {"kind": "measurement", "name": "y", "sub": "oratory1990", "site_url": ae},
                 {"kind": "measurement", "name": "y", "sub": "a \u00b7 in-ear \u00b7 b", "site_url": ae},
                 {"kind": "measurement", "name": "Headphone y", "sub": "x", "site_url": "https://aden.squig.link/headphones/"}]
        out["item forms"] = [[it, db.item_form(dict(it))] for it in items]
        self.reset(squigsites=False)
        out["item forms without squig.link's list"] = [[it, db.item_form(dict(it))] for it in items]

    def ids(self, out):
        """Entry ids (TS-T34): the first part of each, and the whole ids of a list with names met twice."""
        db = self.db
        ae = db.SITES[0]["url"]
        ids = [["https://squig.link/", {"kind": "measurement", "name": "Truthear Gate", "ref": {"file": "Truthear Gate"}}],
               ["https://squig.link/", {"kind": "target", "name": "\u2206 5128DF", "ref": {"file": "\u2206 5128DF Target"}}],
               [ae, {"kind": "measurement", "name": "Fl\u00fcgel \u00e9 \u20ac \U0001f600", "ref": {"url": "https://x/%C3%BC"}}],
               ["https://a.test/", {"kind": "measurement", "name": "M", "ref": {"file": "M", "samples": 3}}],
               ["https://a.test/", {"kind": "measurement", "name": "M", "ref": {"file": "M", "files": ["M", "N"]}}],
               ["https://a.test/", {"kind": "measurement", "name": "M"}],
               ["https://a.test/", {"kind": "measurement", "name": "M", "ref": {}}],
               ["https://a.test/", {"kind": "measurement", "name": "tab\t\"q\" \\ \x01", "ref": {"samples": True, "file": "z"}}],
               ["https://a.test/", {"kind": "measurement", "name": "M", "ref": {"file": "M", "samples": 3.0}}]]
        out["ids"] = [[u, it, db.entry_base(u, it)] for u, it in ids]
        entries = [{"site_url": "https://a/", "kind": "measurement", "name": "Aria", "ref": {"file": "A1"}},
                   {"site_url": "https://a/", "kind": "measurement", "name": "Aria", "ref": {"file": "A2"}},
                   {"site_url": "https://a/", "kind": "target", "name": "Aria", "ref": {"file": "A1"}},
                   {"site_url": "https://b/", "kind": "measurement", "name": "Aria", "ref": {"file": "A1"}},
                   {"site_url": "https://a/", "kind": "measurement", "name": "Aria", "ref": {"file": "A1"}},
                   {"site_url": "https://a/", "kind": "measurement", "name": "B", "ref": {"file": "B"}, "h": "abc"},
                   {"site_url": "https://a/", "kind": "measurement", "name": "C", "ref": {"file": "C"}, "h": "abc"},
                   {"site_url": "https://a/", "kind": "measurement", "name": "D", "ref": {"file": "D"}, "h": ""},
                   {"site_url": "https://a/", "kind": "measurement", "name": "E", "ref": {"file": "E"}, "h": "abc-2"}]
        given = json.loads(json.dumps(entries))
        db.assign_ids(entries)
        out["assigned"] = [given, entries]

    def cache(self, out):
        """The lists file read (load_cache) from odd texts, and written (_save_cache)."""
        db = self.db
        good = {"time": 1.0, "v": 2, "items": [{"kind": "target", "name": "N", "ref": {"file": "N"}}]}
        texts = ["", "null", "[]", "[" * 200_000, "{}", "{} trailing",
                 ' \n{ "a" : {"time": 1, "items": [{"kind": "k", "name": "n"}]} ,\t"b":{} }\n x',
                 json.dumps({"https://a/": good, "https://b/": {"v": 2, "time": "x"}, "https://c/": "x",
                             "https://d/": dict(good, items=[None, {"kind": 5}, good["items"][0]])}),
                 json.dumps({"https://a/": {"time": 1.0, "items": [{"kind": "target", "name": "A", "h": ["x"],
                                                                    "ref": {"file": ["no"], "samples": "3", "url": 5}},
                                                                   {"kind": "measurement", "name": "B", "sub": None, "tag": 5,
                                                                    "ref": {"file": "B", "samples": 3}}]}}),
                 '{"https://a/": {"items": [], "time": true, "x": 1, "conf": [1]}, "https://a/": {"time": 2, "items": []}}',
                 json.dumps({"u": {"time": 1, "items": [{"kind": "k", "name": "n", "ref": None},
                                                        {"kind": "k", "name": "m", "h": "hh", "ref": {"files": ["a", 1]}, "dup": 1,
                                                         "form": "hp", "sub": "s", "extra": [1]}]}}),
                 "\ufeff" + json.dumps({"u": {"time": 1e300, "items": []}}), '{"u": {"time": 1, "items": []}, }',
                 json.dumps({"u": {"time": 10 ** 30, "items": [], "v": 2.0}})]
        out["cache loads"] = []
        for t in texts:
            with open(db.CACHE_PATH, "w", encoding="utf-8") as fh:
                fh.write(t)
            out["cache loads"].append([t, db.load_cache()])
        caches = [{}, {"https://a/": {"time": 1.0, "v": 2, "items": [{"kind": "target", "name": "N\u00e9 \U0001f600"}], "conf": None}},
                  {"https://b/": {"time": 1797681600.123456, "items": [], "conf": {"base": "x", "samples": 0}, "v": 2},
                   "https://a/": {}}]
        out["cache saves"] = []
        for c in caches:
            db._save_cache(c)
            out["cache saves"].append([c, self.read(db.CACHE_PATH)])

    def marks(self, out):
        """The list-only marks: read from odd files, the 7 days, a mark in the future, a refusal kept beside another
        process's mark, and the links of a list-only database's entries."""
        db = self.db
        self.reset()
        now = FIXED_TIME
        texts = ["", "[]", '{"sites": 5}', '{"sites": {"https://a.test": 1, "b": "x", "c": true, "d": 2.5, "e": null}}',
                 json.dumps({"sites": {"https://precog.squig.link": now - 3600}})]
        out["marks read"] = []
        for t in texts:
            with open(db.LIST_ONLY_PATH, "w", encoding="utf-8") as fh:
                fh.write(t)
            out["marks read"].append([t, db.load_refusals()])
        site = {"name": "P", "short": "P", "url": "https://precog.squig.link/"}
        cases = []
        for label, at in (("an hour ago", now - 3600), ("6 days ago", now - 6 * 86400), ("8 days ago", now - 8 * 86400),
                          ("in the future", now + 60), ("just now", now)):
            with open(db.LIST_ONLY_PATH, "w", encoding="utf-8") as fh:
                json.dump({"sites": {"https://precog.squig.link": at}}, fh)
            db.load_refusals()
            cases.append([label, at, db.list_only(site), db.list_only(dict(site, type="autoeq")),
                          db.list_only(dict(site, browse=True, url="https://other.test/"))])
        out["list only"] = cases
        # (a refusal kept, another process's marks kept meanwhile, one taken away, one taken away that wasn't there)
        self.reset()
        steps = []
        db._keep_refusal("https://a.test/", True)
        steps.append(["keep https://a.test/", None, self.read(db.LIST_ONLY_PATH), dict(db._marks["sites"])])
        other = json.dumps({"sites": {"https://a.test": 5, "https://b.test": now - 10, "c.test": 1}})
        with open(db.LIST_ONLY_PATH, "w", encoding="utf-8") as fh:
            fh.write(other)
        db._keep_refusal("https://C.TEST/ ", True)
        steps.append(["another process kept marks, then keep https://C.TEST/ ", other, self.read(db.LIST_ONLY_PATH),
                      dict(db._marks["sites"])])
        db._keep_refusal("https://b.test/", False)
        steps.append(["take away https://b.test/", None, self.read(db.LIST_ONLY_PATH), dict(db._marks["sites"])])
        db._keep_refusal("https://never.test/", False)
        steps.append(["take away one that isn't there", None, self.read(db.LIST_ONLY_PATH), dict(db._marks["sites"])])
        out["keep refusal"] = steps
        conf = {"targets_base": "https://m/"}
        links = [["https://a.test/", {"ref": {"file": "Aria 2023"}}, None], ["https://a.test/?lang=en", {"ref": {"file": "A B"}}, {}],
                 ["https://a.test/", {"ref": {"file": "Harman, 2019"}}, None], ["https://a.test/", {"ref": {"file": "A,B Target"}}, None],
                 ["https://a.test/", {"ref": {"file": "x"}}, conf], ["https://a.test/", {"ref": {}}, None], ["https://a.test/", {}, None],
                 ["https://a.test/", {"ref": {"file": ""}}, None], ["https://a.test/", {"ref": {"file": "\u00e9 100% /x?y#z"}}, None],
                 ["https://a.test/", {"ref": {"file": "x"}}, {"targets_base": ""}], ["https://a.test/", {"ref": {"file": "x"}}, {"targets_base": 0}]]
        out["links"] = [[u, it, c, db.entry_link(u, it, c)] for u, it, c in links]

    def refreshes(self, out):
        """Whole refreshes of the tests' lists (tests\\fixtures\\db, their time an hour before the fixed clock's), with
        saved answers, errors and marks; then a refusal learned while the lists are in use."""
        db = self.db
        with open(os.path.join(self.app.source, "tests", "fixtures", "db", "databases.json"), encoding="utf-8") as fh:
            tests_lists = json.load(fh)
        for c in tests_lists.values():
            c["time"] = FIXED_TIME - 3600
        known = {s["url"]: s for s in db.SITES}
        sites = [known[u] for u in tests_lists]
        crin = {"name": "Crin site", "short": "Crin", "url": "https://crin.test/", "group": "iem"}
        modern = {"name": "Modern", "short": "Mod", "url": "https://modern.test/", "group": "hp", "extra": True}
        old = dict(tests_lists)
        old["https://crin.test/"] = {"time": FIXED_TIME - 4 * 86400, "items": [{"kind": "measurement", "name": "Old", "ref": {"file": "Old"}}],
                                     "conf": {}, "v": 2}
        old["https://modern.test/"] = {"time": FIXED_TIME - 60, "items": [{"kind": "measurement", "name": "Older version", "h": "x1"}],
                                       "conf": {"targets_base": "https://modern.test/t/"}, "v": 1}
        old["https://down.test/"] = {"time": FIXED_TIME - 4 * 86400, "v": 2,
                                     "items": [{"kind": "measurement", "name": "Kept", "sub": "B", "tag": "D", "ref": {"file": "Kept"}}],
                                     "conf": {"targets": [{"type": "T", "files": ["Kept T"]}]}}
        down = {"name": "Down", "short": "D", "url": "https://down.test/", "group": "iem"}
        query = {"name": "Query", "short": "Q", "url": "https://query.test/iems/?lang=en", "browse": True}
        scenarios = [
            ("the tests' lists, recent: read, ids worked out once and written", tests_lists, None, sites, False),
            ("the tests' lists forced: every list fetched (none can be: each keeps its older list)", tests_lists, None, sites, True),
            ("lists to fetch: one older than 3 days, one of an older version, one that fails, one list only, one that is new",
             old, None, sites + [crin, modern, down, query, {"name": "Plain", "short": "Pl", "url": "https://plain.test/"}], False),
            ("refusal marks: a recent one, an old one and one in the future", tests_lists,
             {"sites": {"https://precog.squig.link": FIXED_TIME - 3600, "https://squig.link": FIXED_TIME - 8 * 86400,
                        "https://listener800.github.io/5128iem.html": FIXED_TIME + 3600}}, sites, False),
            ("a database twice", tests_lists, None, sites[:2] + [sites[1]], False),
        ]
        out["refreshes"] = []
        for name, cache, marks, these, force in scenarios:
            self.reset()
            with open(db.CACHE_PATH, "w", encoding="utf-8") as fh:
                json.dump(cache, fh, indent=1, ensure_ascii=False)
            before = self.read(db.CACHE_PATH)
            if marks is not None:
                with open(db.LIST_ONLY_PATH, "w", encoding="utf-8") as fh:
                    json.dump(marks, fh)
            os.utime(db.CACHE_PATH, (1, 1))
            db.refresh_now(these, force)
            written = os.path.getmtime(db.CACHE_PATH) != 1
            out["refreshes"].append({
                "name": name, "cache before": before, "marks": marks, "sites": [site_dict(s) for s in these], "force": force,
                "status": db.status(), "items": [entry_out(it) for it in db.items()],
                "cache after": self.read(db.CACHE_PATH) if written else None, "confs": dict(db._confs)})
        self.reset()
        with open(db.CACHE_PATH, "w", encoding="utf-8") as fh:
            json.dump(tests_lists, fh, indent=1, ensure_ascii=False)
        before = self.read(db.CACHE_PATH)
        db.refresh_now(sites, False)
        db._learn_refusal("https://precog.squig.link/")
        out["learned refusal"] = {"site": "https://precog.squig.link/", "cache before": before,
                                  "sites": [site_dict(s) for s in sites], "status": db.status(),
                                  "items": [entry_out(it) for it in db.items()], "marks": self.read(db.LIST_ONLY_PATH)}


def record_lists(app):
    r = Recording(app)
    out = {"saved": r.answers_json(), "time": FIXED_TIME}
    with fixed_clock():
        r.parts(out)
        r.directory(out)
        r.sites(out)
        r.ids(out)
        r.cache(out)
        r.marks(out)
        r.refreshes(out)
    return out


def main():
    with app_copy() as app:
        data_net = record_net()
        data_lists = record_lists(app)
        write_fixture(OUT_NET, data_net)
        # (escaped: a config's \uD83D read alone is half a character, which only an escape can hold)
        write_fixture(OUT_LISTS, data_lists, ensure_ascii=True)


if __name__ == "__main__":
    main()
