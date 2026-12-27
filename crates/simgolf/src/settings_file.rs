//! settings.json, the one file every preference is kept in: each screen reads it and writes its own keys back through here,
//! so one stopped write or one bad file cannot take all of them (issue #342).
//!
//! * A write goes to a new file beside it that then takes its name (`fsutil::replace_file`), so the game being killed or
//!   the storage running full half-way leaves the old settings as they were.
//! * Natively every write is followed by a copy, [`BACKUP`]. (A browser's stores keep a file whole or not at all, and are
//!   small, so there is none there.)
//! * A settings.json that does not read is kept as [`DAMAGED`], never written over, and the copy takes its place; with no
//!   copy that reads, the game starts with the defaults. Either way the player is told ([`take_trouble`]).
//!
//! No settings.json at all is a new player, or one who deleted it to start afresh: the copy is not brought back then.
use serde_json::Value;
use std::cell::Cell;
use std::path::Path;

/// The copy of the last settings written.
pub const BACKUP: &str = "settings.json.bak";
/// The last settings.json that did not read, kept for the player.
pub const DAMAGED: &str = "settings.json.damaged";

/// What became of a settings.json that did not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The copy took its place.
    Restored,
    /// There was no copy that reads: the defaults.
    Lost,
}

thread_local! {
    static TROUBLE: Cell<Option<Trouble>> = const { Cell::new(None) };
}

/// What happened to a damaged settings.json in this run, once.
pub fn take_trouble() -> Option<Trouble> {
    TROUBLE.with(Cell::take)
}

/// The settings (an empty object for a new player).
pub fn read() -> Value {
    read_in(&crate::app::save_dir())
}

/// Writes the settings: `v` is what [`read`] gave with the caller's keys changed. False when they could not be written
/// (the ones there before are then still whole).
pub fn write(v: &Value) -> bool {
    write_in(&crate::app::save_dir(), v)
}

/// The settings in `data`: a JSON object, or nothing.
fn parse(data: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(data).ok().filter(Value::is_object)
}

/// [`read`] in the save folder `dir`.
pub fn read_in(dir: &Path) -> Value {
    let path = dir.join(crate::hd::SETTINGS_FILE);
    let empty = || Value::Object(Default::default());
    let copy = || sg_core::fsutil::read_file(dir.join(BACKUP)).and_then(|d| parse(&d));
    let Some(data) = sg_core::fsutil::read_file(&path) else {
        // there, but the system does not let the game read it just now (another program has it open): the copy, so that
        // the next write does not leave the caller's keys alone in it
        return if sg_core::fsutil::exists(&path) { copy().unwrap_or_else(empty) } else { empty() };
    };
    if let Some(v) = parse(&data) {
        return v;
    }
    sg_core::fsutil::write_file(dir.join(DAMAGED), &data);
    let copy = copy();
    let trouble = if copy.is_some() { Trouble::Restored } else { Trouble::Lost };
    crate::bugreport::warn(&format!("settings.json does not read ({} bytes, kept as {DAMAGED}): {trouble:?}", data.len()));
    TROUBLE.with(|t| t.set(Some(trouble)));
    let v = copy.unwrap_or_else(empty);
    write_in(dir, &v);
    v
}

/// [`write`] in the save folder `dir`.
pub fn write_in(dir: &Path, v: &Value) -> bool {
    let Ok(text) = serde_json::to_string_pretty(v) else { return false };
    let path = dir.join(crate::hd::SETTINGS_FILE);
    if !sg_core::fsutil::replace_file(&path, text.as_bytes(), true) {
        crate::bugreport::warn("settings.json could not be written");
        return false;
    }
    if !cfg!(target_arch = "wasm32") {
        sg_core::fsutil::replace_file(dir.join(BACKUP), text.as_bytes(), false);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hd::SETTINGS_FILE;
    use serde_json::json;

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("opensgolf-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        take_trouble();
        d
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_copy_takes_its_place() {
        let d = folder("copy");
        let v = json!({"language": "de", "ui_extras": {"history": true}});
        assert!(write_in(&d, &v));
        assert_eq!(read_in(&d), v);
        assert_eq!(take_trouble(), None);
        // cut short, emptied, filled with zeros (a power cut), or not an object
        let whole = std::fs::read(d.join(SETTINGS_FILE)).unwrap();
        for bad in [&whole[..whole.len() / 2], b"", &[0; 64], b"[1]"] {
            std::fs::write(d.join(SETTINGS_FILE), bad).unwrap();
            assert_eq!(read_in(&d), v);
            assert_eq!(take_trouble(), Some(Trouble::Restored));
            assert_eq!(std::fs::read(d.join(DAMAGED)).unwrap(), bad);
            // the file itself is whole again
            assert_eq!(read_in(&d), v);
            assert_eq!(take_trouble(), None);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn without_a_copy_the_defaults_and_the_damaged_file_is_still_kept() {
        let d = folder("none");
        std::fs::write(d.join(SETTINGS_FILE), b"{\"language\": \"d").unwrap();
        assert_eq!(read_in(&d), json!({}));
        assert_eq!(take_trouble(), Some(Trouble::Lost));
        // the first setting saved does not touch it
        assert!(write_in(&d, &json!({"language": "fr"})));
        assert_eq!(std::fs::read(d.join(DAMAGED)).unwrap(), b"{\"language\": \"d");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_deleted_file_is_a_fresh_start() {
        let d = folder("fresh");
        assert!(write_in(&d, &json!({"language": "de"})));
        std::fs::remove_file(d.join(SETTINGS_FILE)).unwrap();
        assert_eq!(read_in(&d), json!({}));
        assert_eq!(take_trouble(), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
