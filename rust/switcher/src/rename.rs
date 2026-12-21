//! A profile renamed, and a profile deleted (app\switcher\core.py's rename_profile, _rename_source and remove_profile:
//! Profiles' Rename… and Delete…, and the rename symbol on a device's card).
//!
//! A rename names the profile's file in APO's profiles folder after it too (the owner, 2026-12-01: the folder and
//! APO's own editor showed another name than the app). The file is copied under the new name first, switcher.txt is
//! written, and only then the old file goes, so APO never reads a line that names a missing file; when only capitals
//! differ it is one rename. The file the profile was made from (its "From") is renamed too, in its own folder (the
//! owner: "the eq file itself, not just the profile"), when it is still there, reads as an EQ file and isn't in APO's
//! config folder (config.txt can name it).

use std::io;
use std::path::Path;

use base::files;
use base::pyjson::Value;
use base::words;

use crate::profiles::{file_name, read_eq};
use crate::state::{Switcher, Told, What, text_of};

/// os.path.splitext's extension on Windows ("" when none).
fn extension(path: &str) -> &str {
    base::ntpath::splitext(path).1
}

impl Switcher {
    /// A text field of a profile's record set (nothing when the profile has no record).
    fn set_profile_text(&mut self, pid: &str, key: &str, text: &str) {
        if let Some(Value::Dict(p)) = self.profiles_mut().get_mut(pid) {
            p.insert(key.to_owned(), Value::from(text));
        }
    }

    /// A profile's new name (80 characters at most, made unique), and its file in APO's profiles folder named after
    /// it (a file of that name already there: " 2", " 3"… after it); a copy that fails keeps the old file name, and
    /// the profile is renamed all the same. Also the file it was made from (see the module's words). Without APO's
    /// config folder only those two change: no file of APO's is touched. False, and nothing changed: no such profile,
    /// or an empty name.
    pub fn rename_profile(&mut self, pid: &str, name: &str) -> io::Result<bool> {
        let name = words::cut(words::strip(name), 80).to_owned();
        let Some(old_file) = self.profile_file(pid) else { return Ok(false) };
        if name.is_empty() {
            return Ok(false);
        }
        let name = self.unique_name(&name, Some(pid));
        self.set_profile_text(pid, "name", &name);
        let mut gone = None;
        // (without APO's config folder the profiles folder would be relative: 1.7.17 then copied and deleted the
        // files of an "AutoEQ Studio\profiles" folder in the folder the app was started from)
        if self.apo.config.is_some() && !self.read_only {
            let folder = self.apo.profiles();
            let old = folder.join(&old_file);
            let (mut file, mut n) = (file_name(&name, ""), 2);
            // (another profile's file, or a file put there by hand)
            while words::lower(&file) != words::lower(&old_file) && folder.join(&file).exists() {
                file = file_name(&name, &format!(" {n}"));
                n += 1;
            }
            if file != old_file && old.is_file() {
                let new = folder.join(&file);
                let done = if words::lower(&file) == words::lower(&old_file) {
                    // (only capitals differ: the same file to Windows)
                    files::replace(&old, &new)
                } else {
                    std::fs::read(&old)
                        .and_then(|raw| files::write_atomic(&new, &raw))
                        .map(|()| gone = Some(old.clone()))
                };
                match done {
                    Ok(()) => self.set_profile_text(pid, "file", &file),
                    Err(_) => gone = None,
                }
            }
        }
        self.rename_source(pid);
        self.save()?;
        self.apply(false);
        if let Some(old) = gone {
            let _ = files::remove_file(&old);
        }
        self.tell(Told::new(What::Profiles));
        Ok(true)
    }

    /// The file a profile was made from, named after the profile in its own folder with its own ending, never over
    /// another file (" (2)"… after the name then), and the other profiles made from it told. Left as it is: a file
    /// that is gone (a profile from Use on device was made from a file of a moment), one that isn't an EQ file (a
    /// settings file from a backup could name any file of yours), one in Equalizer APO's config folder, one that
    /// Windows won't rename.
    fn rename_source(&mut self, pid: &str) {
        if self.read_only {
            return;
        }
        let Some(p) = self.profiles().get(pid).and_then(Value::as_dict) else { return };
        let (Some(src), Some(name)) = (text_of(p, "source").filter(|s| !s.is_empty()), text_of(p, "name")) else {
            return;
        };
        let (src, name) = (src.to_owned(), name.to_owned());
        let src_path = Path::new(&src);
        if !src_path.is_file() || read_eq(src_path).is_err() {
            return;
        }
        if self.apo.config.as_ref().is_some_and(|config| files::inside(src_path, config)) {
            return;
        }
        let folder = src_path.parent().unwrap_or(Path::new(""));
        let ext = extension(&src);
        let want = files::safe_name(&name, "EQ", 80, false);
        let (mut new, mut n) = (folder.join(format!("{want}{ext}")), 2);
        let same = |a: &str, b: &str| words::normcase(a) == words::normcase(b);
        while !same(&new.to_string_lossy(), &src) && new.exists() {
            new = folder.join(format!("{want} ({n}){ext}"));
            n += 1;
        }
        let new_text = new.to_string_lossy().into_owned();
        if new_text == src || files::replace(src_path, &new).is_err() {
            return;
        }
        for other in self.profiles_mut().values_mut() {
            if let Value::Dict(other) = other
                && same(text_of(other, "source").unwrap_or(""), &src)
            {
                other.insert("source".to_owned(), Value::from(new_text.as_str()));
            }
        }
    }

    /// A profile deleted (Profiles' Delete…, no Undo): off every device (a device that had it on goes off, its last EQ
    /// forgotten, its EQ off for now ended), the settings saved and switcher.txt written, then its file deleted (not
    /// without APO's config folder: 1.7.17 then deleted any "AutoEQ Studio\profiles\{file}" in the folder the app was
    /// started from).
    pub fn remove_profile(&mut self, pid: &str) -> io::Result<()> {
        let Some(Value::Dict(p)) = self.profiles_mut().shift_remove(pid) else { return Ok(()) };
        if p.is_empty() {
            return Ok(());
        }
        let id = Value::from(pid);
        let keys: Vec<String> = self.device_records().map_or_else(Vec::new, |d| d.keys().cloned().collect());
        for key in keys {
            let Some(d) = self.record_mut(&key) else { continue };
            if let Some(Value::List(ids)) = d.get_mut("profiles")
                && let Some(at) = ids.iter().position(|i| *i == id)
            {
                ids.remove(at);
            }
            let was_on = d.get("active") == Some(&id);
            if was_on {
                d.insert("active".to_owned(), Value::Null);
                // (the EQ it had on last is this one: "off" is not matched to an older one)
                d.shift_remove("last");
            }
            if d.get("last") == Some(&id) {
                d.shift_remove("last");
            }
            if was_on {
                self.clear_compare(&key);
            }
        }
        self.save()?;
        self.apply(false);
        if let Some(file) = text_of(&p, "file")
            && self.apo.config.is_some()
        {
            let _ = files::remove_file(&self.apo.profiles().join(file));
        }
        self.tell(Told::new(What::Profiles));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::extension;

    #[test]
    fn extensions_as_python_splits_them() {
        let got: Vec<&str> =
            ["C:\\x\\a.txt", "C:\\x\\a.b.TXT", "C:\\x.y\\a", "C:\\x\\.txt", "C:\\x\\..txt", "a.", "C:/x/b.cfg"]
                .iter()
                .map(|p| extension(p))
                .collect();
        assert_eq!(got, [".txt", ".TXT", "", "", "", ".", ".cfg"]);
    }
}
