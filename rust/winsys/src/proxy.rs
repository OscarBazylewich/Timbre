//! Windows' proxy setting for this user, read for net (which never reads the registry itself), as 1.7.17's urllib
//! read it (getproxies_registry, proxy_bypass_registry): ProxyEnable's truth, and str() of ProxyServer and
//! ProxyOverride. Read only.

use net::WindowsProxy;

use crate::registry::{Hive, Registry};

/// Where Windows keeps the user's proxy setting (HKCU).
pub const INTERNET_SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// The proxy setting: off when ProxyEnable is missing or false in Python's eyes; each text as Python's str() of the
/// value, None when missing.
pub fn windows_proxy(registry: &dyn Registry) -> WindowsProxy {
    let value = |name: &str| registry.value(Hive::CurrentUser, INTERNET_SETTINGS, name);
    WindowsProxy {
        proxy_enable: value("ProxyEnable").is_some_and(|v| v.truthy()),
        proxy_server: value("ProxyServer").map(|v| v.py_str()),
        proxy_override: value("ProxyOverride").map(|v| v.py_str()),
    }
}
