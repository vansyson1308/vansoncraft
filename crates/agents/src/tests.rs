use super::*;

/// A computer of its own in a temporary folder: a home, the Windows folders inside it, no
/// client programs.
fn places(dir: &Path) -> Places {
    Places {
        home: Some(dir.join("home")),
        app_data: Some(dir.join("home/AppData/Roaming")),
        local_app_data: Some(dir.join("home/AppData/Local")),
        codex_home: None,
        xdg_data_home: Some(dir.join("home/.local/share")),
        path: vec![dir.join("bin")],
        client_programs: false,
        settings_files: vec![],
    }
}

fn entry() -> Entry {
    Entry::desktop(Path::new("/opt/vansoncraft/bin/vansoncraft-cli"), 7979)
}

#[test]
fn every_client_is_connected_through_its_file_and_disconnected_again_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let claude_code = "{\r\n\t\"numStartups\": 12,\r\n\t\"mcpServers\": {\r\n\t\t\"files\": {\"command\": \"npx\"}\r\n\t},\r\n\t\"projects\": {\r\n\t\t\"/w\": {\"mcpServers\": {}}\r\n\t}\r\n}\r\n";
    let codex = "model = \"o4\"\n";
    std::fs::create_dir_all(p.settings_file(Client::Codex).unwrap().parent().unwrap()).unwrap();
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    std::fs::write(p.settings_file(Client::ClaudeCode).unwrap(), claude_code).unwrap();
    std::fs::write(p.settings_file(Client::Codex).unwrap(), codex).unwrap();
    for client in Client::ALL {
        assert!(detect(client, &p).installed, "{client:?}");
        let r = connect(client, &entry(), &p).unwrap();
        assert_eq!((r.done, &r.via), (Done::Added, &Via::File), "{client:?}");
        assert!(entry().matches(r.entry.as_ref().unwrap()));
        assert_eq!(connect(client, &entry(), &p).unwrap().done, Done::Unchanged, "{client:?}: the same entry again");
    }
    let code = std::fs::read_to_string(p.settings_file(Client::ClaudeCode).unwrap()).unwrap();
    assert!(
        code.contains("\"files\": {\"command\": \"npx\"},\r\n\t\t\"vansoncraft\": {\r\n\t\t\t\"args\": [\r\n\t\t\t\t\"mcp\","),
        "tabs and CRLF kept: {code:?}"
    );
    // A new file for Claude Desktop, which had none.
    let desktop = jsonedit::parse(&std::fs::read_to_string(p.settings_file(Client::ClaudeDesktop).unwrap()).unwrap()).unwrap();
    assert_eq!(desktop, json!({"mcpServers": {NAME: entry().json_for(Client::ClaudeDesktop)}}));
    for client in Client::ALL {
        assert_eq!(disconnect(client, &p).unwrap().done, Done::Removed);
        assert_eq!(disconnect(client, &p).unwrap().done, Done::Absent);
    }
    assert_eq!(std::fs::read_to_string(p.settings_file(Client::ClaudeCode).unwrap()).unwrap(), claude_code);
    assert_eq!(std::fs::read_to_string(p.settings_file(Client::Codex).unwrap()).unwrap(), codex);
    let backups = std::fs::read_dir(dir.path().join("home"))
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().contains(".vansoncraft-backup-"))
        .count();
    assert_eq!(backups, 2, "one backup of ~/.claude.json per change");
}

#[test]
fn a_file_another_program_changed_meanwhile_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("settings.json");
    std::fs::write(&f, "{\"a\": 2}").unwrap();
    assert!(!replace_if_unchanged(&f, Some("{\"a\": 1}"), b"{\"a\": 3}").unwrap());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{\"a\": 2}");
    assert!(replace_if_unchanged(&f, Some("{\"a\": 2}"), b"{\"a\": 3}").unwrap());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{\"a\": 3}");
    let leftovers = std::fs::read_dir(dir.path()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).count();
    assert_eq!(leftovers, 0);
}

#[test]
fn a_settings_file_it_cannot_read_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let f = p.settings_file(Client::ClaudeDesktop).unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, "{ not json").unwrap();
    let err = connect(Client::ClaudeDesktop, &entry(), &p).unwrap_err();
    assert!(err.contains("not valid JSON"), "{err}");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{ not json");
}

#[test]
fn uninstalling_removes_only_the_entries_written_and_unchanged_since() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    std::fs::create_dir_all(p.settings_file(Client::Codex).unwrap().parent().unwrap()).unwrap();
    // The user's own Claude Code entry, set up by hand before: the same as VansonCraft's.
    std::fs::write(
        p.settings_file(Client::ClaudeCode).unwrap(),
        serde_json::to_string(&json!({"mcpServers": {NAME: entry().json_for(Client::ClaudeCode)}})).unwrap(),
    )
    .unwrap();
    for client in Client::ALL {
        remember(&record, &connect(client, &entry(), &p).unwrap()).unwrap();
    }
    let owned = read_record(&record).unwrap();
    assert_eq!(
        owned.iter().map(|o| o.client).collect::<Vec<_>>(),
        [Client::ClaudeDesktop, Client::Codex],
        "Claude Code's was already there: not ours"
    );
    // The user changes Codex's entry afterwards.
    let codex = p.settings_file(Client::Codex).unwrap();
    let changed = std::fs::read_to_string(&codex).unwrap().replace("7979", "7980");
    std::fs::write(&codex, &changed).unwrap();
    let reports: Vec<Report> = disconnect_owned(&record, &p).into_iter().map(Result::unwrap).collect();
    let done: Vec<(Client, Done)> = reports.iter().map(|r| (r.client, r.done)).collect();
    assert_eq!(done, [(Client::ClaudeDesktop, Done::Removed), (Client::Codex, Done::LeftChanged)]);
    assert_eq!(read_entry(Client::ClaudeDesktop, &p.settings_file(Client::ClaudeDesktop).unwrap()).unwrap(), None);
    assert_eq!(std::fs::read_to_string(&codex).unwrap(), changed, "left as the user made it");
    assert!(read_entry(Client::ClaudeCode, &p.settings_file(Client::ClaudeCode).unwrap()).unwrap().is_some(), "the user's own entry stays");
    assert!(!record.exists(), "nothing left to remember");
    assert!(disconnect_owned(&record, &p).is_empty());
}

#[test]
fn hashes_do_not_depend_on_key_order() {
    let a: Value = serde_json::from_str(r#"{"command": "x", "args": ["a"], "env": {"B": "1", "A": "2"}}"#).unwrap();
    let b: Value = serde_json::from_str(r#"{"env": {"A": "2", "B": "1"}, "args": ["a"], "command": "x"}"#).unwrap();
    assert_eq!(entry_hash(&a), entry_hash(&b));
    assert_ne!(entry_hash(&a), entry_hash(&json!({"command": "x", "args": ["b"]})));
    assert_eq!(entry_hash(&a).len(), 64);
}

#[test]
fn entries_running_vansoncraft_are_told_apart() {
    assert!(runs_vansoncraft(&json!({"command": "C:\\Programs\\VansonCraft\\vansoncraft-cli.exe"})));
    assert!(runs_vansoncraft(&json!({"command": "/opt/vansoncraft/bin/vansoncraft-cli"})));
    assert!(!runs_vansoncraft(&json!({"command": "npx"})));
    assert!(!runs_vansoncraft(&json!({"args": []})));
}

/// A stand-in for `claude` that records its arguments and writes `~/.claude.json` as the real
/// one would.
#[cfg(unix)]
fn fake_claude(dir: &Path, help: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let log = dir.join("claude.log");
    let settings = dir.join("home/.claude.json");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}'\nif [ \"$3\" = --help ]; then echo '{help}'; exit 0; fi\ncase \"$2\" in\nadd) shift 8; c=\"$1\"; shift; printf '{{\"mcpServers\":{{\"vansoncraft\":{{\"type\":\"stdio\",\"command\":\"%s\",\"args\":[\"%s\",\"%s\",\"%s\"],\"env\":{{}}}}}}}}' \"$c\" \"$1\" \"$2\" \"$3\" > '{settings}';;\nremove) printf '{{\"mcpServers\":{{}}}}' > '{settings}';;\nesac\n",
        log = log.display(),
        settings = settings.display()
    );
    let program = bin.join("claude");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[cfg(unix)]
#[test]
fn claude_code_is_changed_through_its_own_command_line_when_its_help_shows_the_syntax() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("home")).unwrap();
    let program = fake_claude(dir.path(), "Usage: claude mcp add [options] <name> -- <command> [args...] --scope <scope> --transport <transport>");
    let p = Places { client_programs: true, ..places(dir.path()) };
    let r = connect(Client::ClaudeCode, &entry(), &p).unwrap();
    assert_eq!((r.done, &r.via), (Done::Added, &Via::Program(program.clone())));
    let log = std::fs::read_to_string(dir.path().join("claude.log")).unwrap();
    assert!(
        log.contains("mcp add --scope user --transport stdio vansoncraft -- /opt/vansoncraft/bin/vansoncraft-cli mcp --connect 127.0.0.1:7979"),
        "{log}"
    );
    // Another entry: removed first, then added.
    let other = Entry::desktop(Path::new("/opt/vansoncraft/bin/vansoncraft-cli"), 7980);
    assert_eq!(connect(Client::ClaudeCode, &other, &p).unwrap().done, Done::Replaced);
    assert!(std::fs::read_to_string(dir.path().join("claude.log")).unwrap().contains("mcp remove --scope user vansoncraft"));
    assert_eq!(disconnect(Client::ClaudeCode, &p).unwrap().done, Done::Removed);
}

#[cfg(unix)]
#[test]
fn a_command_line_whose_help_does_not_show_the_syntax_is_not_used() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("home")).unwrap();
    fake_claude(dir.path(), "Usage: claude add NAME URL");
    let p = Places { client_programs: true, ..places(dir.path()) };
    let r = connect(Client::ClaudeCode, &entry(), &p).unwrap();
    assert_eq!((r.done, &r.via), (Done::Added, &Via::File), "the file is edited instead");
    let log = std::fs::read_to_string(dir.path().join("claude.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "only asked for its help: {log}");
}

#[cfg(unix)]
#[test]
fn an_entry_written_in_the_file_is_removed_from_the_file_even_when_the_client_s_program_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("home")).unwrap();
    fake_claude(dir.path(), "Usage: claude mcp add --scope <scope> --transport <transport>");
    let settings = dir.path().join("home/.claude.json");
    let before = "{\n  \"mcpServers\": {\n    \"files\": {}\n  }\n}\n";
    std::fs::write(&settings, before).unwrap();
    let by_file = places(dir.path());
    let record = record_path(&by_file).unwrap();
    remember(&record, &connect(Client::ClaudeCode, &entry(), &by_file).unwrap()).unwrap();
    assert!(!read_record(&record).unwrap()[0].by_program);
    let with_program = Places { client_programs: true, ..places(dir.path()) };
    let reports: Vec<Report> = disconnect_owned(&record, &with_program).into_iter().map(Result::unwrap).collect();
    assert_eq!((reports[0].done, &reports[0].via), (Done::Removed, &Via::File));
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), before, "byte for byte");
    assert!(!dir.path().join("claude.log").exists(), "claude was never run");
}

#[cfg(unix)]
#[test]
fn a_linked_settings_file_stays_a_link_and_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    // Codex's settings kept in a dotfiles folder, linked from where Codex reads them.
    let real = dir.path().join("dotfiles/config.toml");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "model = \"o4\"\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = p.settings_file(Client::Codex).unwrap();
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert_eq!(connect(Client::Codex, &entry(), &p).unwrap().done, Done::Added);
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "still a link");
    assert!(std::fs::read_to_string(&real).unwrap().contains("[mcp_servers.vansoncraft]"), "the file it names changed");
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn uninstalling_puts_back_an_entry_it_replaced_and_keeps_only_the_newest_backups() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    let f = p.settings_file(Client::ClaudeDesktop).unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mine = json!({"command": "C:\\tools\\drawing-server.exe", "args": ["--stdio"], "env": {"X": "1"}});
    let before = serde_json::to_string_pretty(&json!({"mcpServers": {NAME: mine}})).unwrap();
    std::fs::write(&f, &before).unwrap();
    let r = connect(Client::ClaudeDesktop, &entry(), &p).unwrap();
    assert_eq!((r.done, r.previous.as_ref()), (Done::Replaced, Some(&mine)));
    remember(&record, &r).unwrap();
    let reports: Vec<Report> = disconnect_owned(&record, &p).into_iter().map(Result::unwrap).collect();
    assert_eq!(reports[0].done, Done::Restored);
    assert_eq!(read_entry(Client::ClaudeDesktop, &f).unwrap(), Some(mine.clone()), "the user's own entry is back");
    // Many changes: the newest backups stay.
    for port in 0..8 {
        connect(Client::ClaudeDesktop, &Entry::desktop(Path::new("/opt/v/vansoncraft-cli"), 8000 + port), &p).unwrap();
    }
    let backups = std::fs::read_dir(f.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".vansoncraft-backup-"))
        .count();
    assert_eq!(backups, 5);
}

#[test]
fn a_record_it_cannot_read_is_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    std::fs::create_dir_all(record.parent().unwrap()).unwrap();
    std::fs::write(&record, "{ broken").unwrap();
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    let r = connect(Client::ClaudeDesktop, &entry(), &p).unwrap();
    assert!(remember(&record, &r).is_err());
    assert_eq!(std::fs::read_to_string(&record).unwrap(), "{ broken");
    assert!(disconnect_owned(&record, &p)[0].is_err(), "and nothing is removed on uninstall");
    assert!(read_entry(Client::ClaudeDesktop, &p.settings_file(Client::ClaudeDesktop).unwrap()).unwrap().is_some());
}

#[test]
fn applying_twice_keeps_what_the_first_entry_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    let f = p.settings_file(Client::ClaudeDesktop).unwrap();
    // No entry first; VansonCraft's, then VansonCraft's on another port.
    remember(&record, &connect(Client::ClaudeDesktop, &entry(), &p).unwrap()).unwrap();
    let again = connect(Client::ClaudeDesktop, &Entry::desktop(Path::new("/opt/vansoncraft/bin/vansoncraft-cli"), 7980), &p).unwrap();
    assert_eq!(again.done, Done::Replaced);
    remember(&record, &again).unwrap();
    assert_eq!(read_record(&record).unwrap()[0].previous, None, "VansonCraft's own older entry is not what it replaced");
    let reports: Vec<Report> = disconnect_owned(&record, &p).into_iter().map(Result::unwrap).collect();
    assert_eq!(reports[0].done, Done::Removed);
    assert_eq!(read_entry(Client::ClaudeDesktop, &f).unwrap(), None, "nothing of VansonCraft's left");
}

#[test]
fn a_codex_entry_it_cannot_write_back_is_removed_with_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    let f = p.settings_file(Client::Codex).unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, "[mcp_servers.vansoncraft]\ncommand = \"old\"\nstartup_timeout_sec = 30\n").unwrap();
    remember(&record, &connect(Client::Codex, &entry(), &p).unwrap()).unwrap();
    let reports: Vec<Report> = disconnect_owned(&record, &p).into_iter().map(Result::unwrap).collect();
    assert_eq!(reports[0].done, Done::Removed);
    assert!(reports[0].notes[0].contains("startup_timeout_sec") && reports[0].notes[0].contains("by hand"), "{:?}", reports[0].notes);
    assert_eq!(read_entry(Client::Codex, &f).unwrap(), None);
    assert!(!record.exists(), "done: nothing left recorded");
}

#[cfg(unix)]
#[test]
fn the_record_is_owner_only() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    remember(&record, &connect(Client::ClaudeDesktop, &entry(), &p).unwrap()).unwrap();
    assert_eq!(std::fs::metadata(&record).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn an_empty_record_is_an_empty_record() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    std::fs::create_dir_all(record.parent().unwrap()).unwrap();
    std::fs::write(&record, "").unwrap();
    assert_eq!(read_record(&record).unwrap(), vec![]);
    std::fs::create_dir_all(p.claude_desktop_folder().unwrap()).unwrap();
    remember(&record, &connect(Client::ClaudeDesktop, &entry(), &p).unwrap()).unwrap();
    assert_eq!(read_record(&record).unwrap().len(), 1);
}

#[test]
fn an_earlier_entry_that_ran_vansoncraft_too_is_not_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let p = places(dir.path());
    let record = record_path(&p).unwrap();
    let f = p.settings_file(Client::ClaudeDesktop).unwrap();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let by_hand = json!({"command": "D:\\old\\vansoncraft-cli.exe", "args": ["mcp"]});
    std::fs::write(&f, serde_json::to_string(&json!({"mcpServers": {NAME: by_hand}})).unwrap()).unwrap();
    remember(&record, &connect(Client::ClaudeDesktop, &entry(), &p).unwrap()).unwrap();
    let reports: Vec<Report> = disconnect_owned(&record, &p).into_iter().map(Result::unwrap).collect();
    assert_eq!(reports[0].done, Done::Removed);
    assert_eq!(read_entry(Client::ClaudeDesktop, &f).unwrap(), None);
}
