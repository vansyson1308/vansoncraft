//! Claude Desktop's extensions (VC-05), listed without changing them.
//!
//! Claude Desktop unpacks each extension it installs into a folder of its own under `Claude
//! Extensions` in its settings folder; each holds the extension's `manifest.json`, whose `server`
//! says what it runs (<https://www.anthropic.com/research/desktop-extensions>, and the folder as
//! users report it: <https://github.com/anthropics/claude-code/issues/27041>). `doctor` lists them,
//! so that an extension that also runs VansonCraft (a second server beside the settings file's
//! entry) shows.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The folder of Claude Desktop's extensions, inside its settings folder.
pub const FOLDER: &str = "Claude Extensions";
/// The most extension folders read.
const MAX_EXTENSIONS: usize = 256;
/// The largest manifest read.
const MAX_MANIFEST: u64 = 1 << 20;

/// One installed extension.
#[derive(Debug, Clone, PartialEq)]
pub struct Extension {
    pub folder: PathBuf,
    /// Its display name, else its name, else its folder's name.
    pub name: String,
    pub version: Option<String>,
    /// The command its server runs, when the manifest gives one.
    pub command: Option<String>,
    /// Whether that command is a `vansoncraft-cli`.
    pub runs_vansoncraft: bool,
    /// Why its manifest couldn't be read, when it couldn't.
    pub problem: Option<String>,
}

/// The extensions in `settings_folder` (Claude Desktop's), by folder name; none when it has no
/// extensions folder.
pub fn list(settings_folder: &Path) -> Vec<Extension> {
    let Ok(dir) = std::fs::read_dir(settings_folder.join(FOLDER)) else { return vec![] };
    let mut folders: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(MAX_EXTENSIONS).collect();
    folders.sort();
    folders.into_iter().map(|f| read(&f)).collect()
}

fn read(folder: &Path) -> Extension {
    let mut ext = Extension {
        folder: folder.to_path_buf(),
        name: folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        version: None,
        command: None,
        runs_vansoncraft: false,
        problem: None,
    };
    let manifest = folder.join("manifest.json");
    let text = match std::fs::metadata(&manifest) {
        Ok(m) if m.len() > MAX_MANIFEST => Err(format!("its manifest is larger than {} KB", MAX_MANIFEST >> 10)),
        Ok(_) => std::fs::read_to_string(&manifest).map_err(|e| format!("can't read its manifest: {e}")),
        Err(e) => Err(format!("no manifest.json ({e})")),
    };
    let v = text.and_then(|t| {
        serde_json::from_str::<Value>(t.strip_prefix('\u{feff}').unwrap_or(&t)).map_err(|e| format!("its manifest is not valid JSON ({e})"))
    });
    let v = match v {
        Ok(v) => v,
        Err(e) => {
            ext.problem = Some(e);
            return ext;
        }
    };
    let s = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string);
    if let Some(name) = s("display_name").or_else(|| s("name")) {
        ext.name = name;
    }
    ext.version = s("version");
    let config = v.get("server").and_then(|s| s.get("mcp_config"));
    ext.command = config.and_then(|c| c.get("command")).and_then(Value::as_str).map(str::to_string);
    ext.runs_vansoncraft = config.is_some_and(crate::runs_vansoncraft);
    ext
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_are_listed_with_what_they_run_and_nothing_is_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(FOLDER);
        let write = |name: &str, manifest: &str| {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("manifest.json"), manifest).unwrap();
        };
        write(
            "ant.dir.files",
            r#"{"name": "files", "display_name": "Files", "version": "1.2.0", "server": {"type": "node", "mcp_config": {"command": "node", "args": ["${__dirname}/server.js"]}}}"#,
        );
        write(
            "local.vansoncraft",
            r#"{"name": "vansoncraft", "server": {"mcp_config": {"command": "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe", "args": ["mcp"]}}}"#,
        );
        write("broken", "{ nope");
        std::fs::create_dir_all(root.join("empty")).unwrap();
        let before: Vec<_> = walk(dir.path());
        let found = list(dir.path());
        assert_eq!(found.len(), 4);
        let by = |n: &str| found.iter().find(|e| e.folder.ends_with(n)).unwrap();
        assert_eq!((by("ant.dir.files").name.as_str(), by("ant.dir.files").version.as_deref()), ("Files", Some("1.2.0")));
        assert_eq!(by("ant.dir.files").command.as_deref(), Some("node"));
        assert!(!by("ant.dir.files").runs_vansoncraft);
        assert!(by("local.vansoncraft").runs_vansoncraft);
        assert!(by("broken").problem.as_deref().unwrap().contains("not valid JSON"));
        assert!(by("empty").problem.as_deref().unwrap().contains("no manifest.json"));
        assert_eq!(walk(dir.path()), before, "only read");
        assert!(list(&dir.path().join("missing")).is_empty());
    }

    fn walk(p: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = vec![];
        for e in std::fs::read_dir(p).unwrap().flatten() {
            if e.path().is_dir() {
                out.extend(walk(&e.path()));
            } else {
                out.push((e.path(), std::fs::read(e.path()).unwrap()));
            }
        }
        out.sort();
        out
    }
}
