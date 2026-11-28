//! The record of the entries VansonCraft wrote, so that uninstalling it takes out only those, and
//! only while they are as written.
//!
//! The record is a JSON file in VansonCraft's own data folder ([`record_path`]). For each client
//! it holds:
//! - the settings file;
//! - the SHA-256 of the entry written ([`entry_hash`], of the entry with its keys sorted);
//! - how it was written;
//! - the entry it replaced, if any.
//!
//! [`disconnect_owned`] acts only on an entry whose hash still matches. It removes that entry, or
//! puts back the one it replaced. An entry the user changed since (other arguments, another
//! program) is theirs now, and is left.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};

use crate::{Client, Done, Places, Report, Via};

/// The record's file name.
const FILE: &str = "connected-clients.json";
/// The most entries a record keeps (one per client and settings file): the newest.
const MAX_ENTRIES: usize = 64;
/// The largest record read.
const MAX_RECORD_BYTES: u64 = 1 << 20;

/// One entry VansonCraft wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Owned {
    pub client: Client,
    pub settings: PathBuf,
    pub sha256: String,
    /// Written through the client's own command line (else by editing the file): it is removed
    /// the same way, so a file edited in place goes back to what it was.
    pub by_program: bool,
    /// The entry it replaced, put back on uninstall.
    pub previous: Option<Value>,
}

/// The record file: `%LOCALAPPDATA%\VansonCraft\connected-clients.json` on Windows,
/// `~/Library/Application Support/VansonCraft/…` on macOS, `$XDG_DATA_HOME/vansoncraft/…` (else
/// `~/.local/share/vansoncraft/…`) on Linux.
pub fn record_path(places: &Places) -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        places.local_app_data.as_ref()?.join("VansonCraft")
    } else if cfg!(target_os = "macos") {
        places.home.as_ref()?.join("Library/Application Support/VansonCraft")
    } else {
        places.xdg_data_home.clone().or_else(|| places.home.as_ref().map(|h| h.join(".local/share")))?.join("vansoncraft")
    };
    Some(dir.join(FILE))
}

/// The SHA-256 of `entry` with its object keys sorted, in hex.
pub fn entry_hash(entry: &Value) -> String {
    let canonical = canonical(entry).to_string();
    Sha256::digest(canonical.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// `v` with every object's keys in sorted order (whatever order the map keeps).
fn canonical(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let mut out = Map::new();
            for k in keys {
                if let Some(x) = m.get(k) {
                    out.insert(k.clone(), canonical(x));
                }
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

/// The entries in the record at `path`: none when there is no record. An error when it can't be
/// read: then nothing is removed on uninstall, and nothing is written over it.
pub fn read(path: &Path) -> Result<Vec<Owned>, String> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("can't read {}: {e}", path.display())),
        Ok(m) if m.len() > MAX_RECORD_BYTES => return Err(format!("{} is larger than {} KB", path.display(), MAX_RECORD_BYTES >> 10)),
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    // Empty: made owner-only for a first write that then failed ([`write`]); nothing recorded.
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{} is not a record VansonCraft can read ({e})", path.display()))?;
    let list = v.get("entries").and_then(Value::as_array).ok_or_else(|| format!("{} has no entries", path.display()))?;
    let start = list.len().saturating_sub(MAX_ENTRIES);
    Ok(list
        .iter()
        .skip(start)
        .filter_map(|e| {
            Some(Owned {
                client: Client::from_id(e.get("client")?.as_str()?)?,
                settings: PathBuf::from(e.get("settings")?.as_str()?),
                sha256: e.get("sha256")?.as_str()?.to_string(),
                by_program: e.get("via").and_then(Value::as_str) == Some("program"),
                previous: e.get("previous").filter(|p| p.is_object()).cloned(),
            })
        })
        .collect())
}

/// Write `entries` to the record at `path`; an empty record removes the file.
pub fn write(path: &Path, entries: &[Owned]) -> Result<(), String> {
    if entries.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("can't remove {}: {e}", path.display())),
            _ => Ok(()),
        };
    }
    let list: Vec<Value> = entries
        .iter()
        .map(|o| {
            let mut e = json!({
                "client": o.client.id(),
                "settings": o.settings.display().to_string(),
                "sha256": o.sha256,
                "via": if o.by_program { "program" } else { "file" },
            });
            if let (Some(m), Some(p)) = (e.as_object_mut(), &o.previous) {
                m.insert("previous".into(), p.clone());
            }
            e
        })
        .collect();
    let text = serde_json::to_string_pretty(&json!({"version": 1, "entries": list})).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    }
    // The entries replaced may hold secrets (an `env` with API keys): the record is owner-only.
    // Made so before anything is written in it; `write_atomic` keeps a file's permissions.
    #[cfg(unix)]
    if !path.exists() {
        use std::os::unix::fs::OpenOptionsExt as _;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| format!("can't write {}: {e}", path.display()))?;
    }
    vansoncraft_format::write_atomic(path, text.as_bytes()).map_err(|e| format!("can't write {}: {e}", path.display()))
}

/// Record that `report`'s entry is VansonCraft's (after [`crate::connect`] added or replaced it),
/// with the entry it replaced. An entry that was already there as asked keeps whatever the
/// record said about it: the user may have written it. A record that can't be read is left as
/// it is, and this is an error.
pub fn remember(path: &Path, report: &Report) -> Result<(), String> {
    let Some(entry) = &report.entry else { return Ok(()) };
    if !matches!(report.done, Done::Added | Done::Replaced) {
        return Ok(());
    }
    let (same, mut entries): (Vec<Owned>, Vec<Owned>) =
        read(path)?.into_iter().partition(|o| o.client == report.client && o.settings == report.settings);
    // The entry replaced was VansonCraft's own, recorded before: what that one replaced is what
    // uninstalling puts back, not VansonCraft's older entry.
    let previous = match (same.last(), &report.previous) {
        (Some(old), Some(p)) if entry_hash(p) == old.sha256 => old.previous.clone(),
        _ => report.previous.clone(),
    };
    let by_program = matches!(report.via, Via::Program(_));
    entries.push(Owned { client: report.client, settings: report.settings.clone(), sha256: entry_hash(entry), by_program, previous });
    // The newest are kept.
    let extra = entries.len().saturating_sub(MAX_ENTRIES);
    entries.drain(..extra);
    write(path, &entries)
}

/// Uninstalling: for each entry the record at `record` lists, while it is still the entry
/// written, put back the entry it replaced or remove it; leave one changed since. The record
/// keeps nothing afterwards (a failed change stays listed, to be tried again).
pub fn disconnect_owned(record: &Path, places: &Places) -> Vec<Result<Report, String>> {
    let owned = match read(record) {
        Ok(o) => o,
        Err(e) => return vec![Err(e)],
    };
    let mut kept = vec![];
    let mut out = vec![];
    for o in owned {
        let result = disconnect_one(&o, places);
        if result.is_err() {
            kept.push(o.clone());
        }
        out.push(result);
    }
    if let Err(e) = write(record, &kept) {
        out.push(Err(e));
    }
    out
}

fn disconnect_one(owned: &Owned, places: &Places) -> Result<Report, String> {
    let report = |done| Report {
        client: owned.client,
        settings: owned.settings.clone(),
        done,
        via: Via::File,
        backup: None,
        entry: None,
        previous: None,
        notes: vec![],
    };
    let Some(now) = crate::read_entry(owned.client, &owned.settings)? else { return Ok(report(Done::Absent)) };
    if entry_hash(&now) != owned.sha256 {
        // The user's now: left as it is.
        return Ok(Report { entry: Some(now), ..report(Done::LeftChanged) });
    }
    // An earlier entry that ran a VansonCraft too (set up by hand, never recorded) may name a
    // program that is gone: it isn't put back.
    if let Some(previous) = owned.previous.as_ref().filter(|p| !crate::runs_vansoncraft(p)) {
        if crate::can_restore(owned.client, previous) {
            let backup = crate::restore_entry(owned.client, &owned.settings, previous)?;
            return Ok(Report { backup, entry: Some(previous.clone()), ..report(Done::Restored) });
        }
        // An entry this file can't be given back as text (a Codex table with more than a command
        // and its arguments): VansonCraft's is removed, and the earlier one is in the backups.
        let backup = crate::write_settings(owned.client, &owned.settings, None)?;
        let mut r = Report { backup, ..report(Done::Removed) };
        r.notes.push(format!(
            "the `{}` entry it had replaced was {previous}; it can't be written back here as text, so add it again by hand if you want it (an older backup beside {} may still hold it)",
            crate::NAME,
            owned.settings.display()
        ));
        return Ok(r);
    }
    // Removed the way it was written. The record names the file written, which may not be
    // where `places` looks now: then the file is edited.
    let same_file = places.settings_file(owned.client).as_deref() == Some(owned.settings.as_path());
    if owned.by_program && places.client_programs && same_file {
        return crate::disconnect(owned.client, places);
    }
    let backup = crate::write_settings(owned.client, &owned.settings, None)?;
    Ok(Report { backup, ..report(Done::Removed) })
}
