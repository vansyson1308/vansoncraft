//! The record of the entries VansonCraft wrote, so that uninstalling it takes out only those, and
//! only while they are as written.
//!
//! The record is a JSON file in VansonCraft's own data folder ([`record_path`]): for each client,
//! the settings file and the SHA-256 of the entry written ([`entry_hash`], of the entry with its
//! keys sorted). [`disconnect_owned`] removes an entry whose hash still matches; an entry the user
//! changed since (other arguments, another program) is theirs now, and is left.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};

use crate::{Client, Done, Places, Report, Via};

/// The record's file name.
const FILE: &str = "connected-clients.json";
/// The most entries a record keeps (one per client and settings file).
const MAX_ENTRIES: usize = 64;

/// One entry VansonCraft wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owned {
    pub client: Client,
    pub settings: PathBuf,
    pub sha256: String,
    /// Written through the client's own command line (else by editing the file): it is removed
    /// the same way, so a file edited in place goes back to what it was.
    pub by_program: bool,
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

/// The entries in the record at `path` (none when it is missing or unreadable: then nothing is
/// removed on uninstall, which is the safe side).
pub fn read(path: &Path) -> Vec<Owned> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return vec![] };
    v.get("entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_ENTRIES)
        .filter_map(|e| {
            Some(Owned {
                client: Client::from_id(e.get("client")?.as_str()?)?,
                settings: PathBuf::from(e.get("settings")?.as_str()?),
                sha256: e.get("sha256")?.as_str()?.to_string(),
                by_program: e.get("via").and_then(Value::as_str) == Some("program"),
            })
        })
        .collect()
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
        .map(|o| json!({"client": o.client.id(), "settings": o.settings.display().to_string(), "sha256": o.sha256, "via": if o.by_program { "program" } else { "file" }}))
        .collect();
    let text = serde_json::to_string_pretty(&json!({"version": 1, "entries": list})).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path)).map_err(|e| format!("can't write {}: {e}", path.display()))
}

/// Record that `report`'s entry is VansonCraft's (after [`crate::connect`] added or replaced it).
/// An entry that was already there as asked keeps whatever the record said about it: the user
/// may have written it.
pub fn remember(path: &Path, report: &Report) -> Result<(), String> {
    let Some(entry) = &report.entry else { return Ok(()) };
    if !matches!(report.done, Done::Added | Done::Replaced) {
        return Ok(());
    }
    let mut entries: Vec<Owned> = read(path).into_iter().filter(|o| !(o.client == report.client && o.settings == report.settings)).collect();
    let by_program = matches!(report.via, Via::Program(_));
    entries.push(Owned { client: report.client, settings: report.settings.clone(), sha256: entry_hash(entry), by_program });
    write(path, &entries)
}

/// Uninstalling: remove each entry the record at `record` lists, while it is still the entry
/// written; leave one changed since. The record keeps nothing afterwards (a failed removal
/// stays listed, to be tried again).
pub fn disconnect_owned(record: &Path, places: &Places) -> Vec<Result<Report, String>> {
    let mut kept = vec![];
    let mut out = vec![];
    for owned in read(record) {
        let result = disconnect_one(&owned, places);
        if result.is_err() {
            kept.push(owned.clone());
        }
        out.push(result);
    }
    if let Err(e) = write(record, &kept) {
        out.push(Err(e));
    }
    out
}

fn disconnect_one(owned: &Owned, places: &Places) -> Result<Report, String> {
    let report =
        |done| Report { client: owned.client, settings: owned.settings.clone(), done, via: Via::File, backup: None, entry: None, notes: vec![] };
    let Some(now) = crate::read_entry(owned.client, &owned.settings)? else { return Ok(report(Done::Absent)) };
    if entry_hash(&now) != owned.sha256 {
        // The user's now: left as it is.
        return Ok(Report { entry: Some(now), ..report(Done::LeftChanged) });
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
