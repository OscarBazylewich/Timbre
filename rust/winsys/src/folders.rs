//! What Windows says for the places (base::places::System): its Documents and Downloads folders, and where Equalizer
//! APO is installed. The tests' stand-in variables come first (AUTOEQSTUDIO_DOCUMENTS, AUTOEQSTUDIO_DOWNLOADS), so a
//! copy that has them never asks Windows for yours.

use std::sync::Arc;

use base::places::{Env, System};
use windows::Win32::UI::Shell::{
    FOLDERID_Documents, FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};

use crate::registry::{Hive, Registry};

/// Equalizer APO's own key (HKLM): InstallPath, and ConfigPath when the config folder was moved.
pub const APO_KEY: &str = r"SOFTWARE\EqualizerAPO";

/// The folders asked of Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownFolder {
    Documents,
    Downloads,
}

/// A known folder as Windows gives it (it may have been moved, into OneDrive say), or None. Documents is asked as
/// 1.7.17's paths.py asked (no flags); Downloads as Qt's QStandardPaths asked for the picture wait (not checked that
/// it is there), with "\" between its parts where Qt wrote "/".
pub fn known_folder(which: KnownFolder) -> Option<String> {
    let (id, flags) = match which {
        KnownFolder::Documents => (FOLDERID_Documents, KNOWN_FOLDER_FLAG(0)),
        KnownFolder::Downloads => (FOLDERID_Downloads, KF_FLAG_DONT_VERIFY),
    };
    // SAFETY: plain call; the text is COM's and freed by take_com_text.
    unsafe { SHGetKnownFolderPath(&id, flags, None).ok().and_then(|p| crate::win::take_com_text(p)) }
}

/// Equalizer APO's InstallPath and ConfigPath (paths.apo_folders' reads): None when its key or InstallPath isn't
/// there. Only texts count (1.7.17 stopped on a value of another kind); a ConfigPath of another kind is as none.
pub fn apo_keys(registry: &dyn Registry) -> Option<(String, Option<String>)> {
    let install = registry.value(Hive::LocalMachine, APO_KEY, "InstallPath")?.text()?.to_owned();
    let config = registry.value(Hive::LocalMachine, APO_KEY, "ConfigPath").and_then(|v| v.text().map(str::to_owned));
    Some((install, config))
}

/// Windows' answers for the places, with the stand-in variables first.
pub struct WindowsSystem {
    env: Env,
    registry: Arc<dyn Registry>,
    ask: fn(KnownFolder) -> Option<String>,
}

impl WindowsSystem {
    /// For the places of these variables (the same copy base::places works from).
    pub fn new(env: &Env, registry: Arc<dyn Registry>) -> WindowsSystem {
        WindowsSystem { env: env.clone(), registry, ask: known_folder }
    }

    /// With another way of asking for the known folders (tests).
    pub fn with_asker(env: &Env, registry: Arc<dyn Registry>, ask: fn(KnownFolder) -> Option<String>) -> WindowsSystem {
        WindowsSystem { env: env.clone(), registry, ask }
    }
}

impl System for WindowsSystem {
    fn documents(&self) -> Option<String> {
        match self.env.get("AUTOEQSTUDIO_DOCUMENTS") {
            Some(d) => Some(d.to_owned()),
            None => (self.ask)(KnownFolder::Documents),
        }
    }

    fn downloads(&self) -> Option<String> {
        match self.env.get("AUTOEQSTUDIO_DOWNLOADS") {
            Some(d) => Some(d.to_owned()),
            None => (self.ask)(KnownFolder::Downloads),
        }
    }

    fn apo_keys(&self) -> Option<(String, Option<String>)> {
        apo_keys(&*self.registry)
    }
}
