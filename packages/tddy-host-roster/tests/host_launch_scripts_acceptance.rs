//! A host's launch scripts cached in the tddy home's host-level store (#host-launch 1/5): put
//! stores the body inline with its hash, get returns it, a file that does not parse is an error,
//! and the shipped examples carry no real-host data. The per-session roster no longer holds
//! them: launch scripts an older version left there are carried through untouched, never read. Feature: `docs/dev/changesets/2026-12-13-host-launch-script-store.md`

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_host_roster::{
    example_launch_script, HostRosterStore, LaunchScriptStore, LAUNCH_SCRIPTS_FILE,
};
use tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts;
use tddy_host_roster_api::api::roster_values::RosterHostKind;
use tddy_host_roster_scripts::launch_script_sha256;

fn a_store() -> (tempfile::TempDir, LaunchScriptStore) {
    let dir = tempfile::tempdir().expect("a tddy home");
    let store = LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs));
    (dir, store)
}

#[test]
fn a_put_script_is_stored_with_the_sha256_of_its_exact_bytes() {
    // Given a launch scripts store over an empty tddy home
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();

    // When a script is put for a host
    let stored = store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "abc", 42)
        .expect("the script is put");

    // Then it carries the known SHA-256 of "abc" and the put time
    assert_eq!(stored.name, "tddy-start-session");
    assert_eq!(stored.body, "abc");
    assert_eq!(
        stored.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(stored.updated_unix_ms, 42);
    assert_eq!(launch_script_sha256("abc"), stored.sha256);
}

#[test]
fn a_put_script_survives_a_new_store_over_the_same_tddy_home() {
    // Given a script put for one host and another put for a second host
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "echo a", 1)
        .expect("host-a's script is put");
    store
        .put_launch_script(tddy_home, "host-b", "tddy-start-session", "echo b", 2)
        .expect("host-b's script is put");

    // When a new store reads the same dir, as after a daemon restart
    let reopened = LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs));
    let for_a = reopened
        .launch_scripts(tddy_home, "host-a")
        .expect("host-a's scripts are read");

    // Then only host-a's script comes back, with its body intact
    assert_eq!(for_a.host_id, "host-a");
    assert_eq!(for_a.scripts.len(), 1);
    assert_eq!(for_a.scripts[0].body, "echo a");
}

#[test]
fn putting_a_script_of_the_same_name_replaces_it_and_keeps_the_others() {
    // Given two scripts cached for a host
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "old", 1)
        .expect("the first script is put");
    store
        .put_launch_script(tddy_home, "host-a", "extra.sh", "keep", 1)
        .expect("the second script is put");

    // When the first is put again with a new body
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "new", 9)
        .expect("the replacement is put");

    // Then the set holds the new body once, and the other script untouched
    let set = store
        .launch_scripts(tddy_home, "host-a")
        .expect("the set is read");
    assert_eq!(set.scripts.len(), 2);
    let start = set
        .scripts
        .iter()
        .find(|s| s.name == "tddy-start-session")
        .expect("the start script is there");
    assert_eq!(start.body, "new");
    assert_eq!(start.updated_unix_ms, 9);
}

#[test]
fn a_host_with_no_scripts_reads_as_an_empty_set_not_an_error() {
    // Given an empty tddy home
    let (_dir, store) = a_store();

    // When a host's scripts are read
    let set = store
        .launch_scripts(_dir.path(), "host-never-seen")
        .expect("an unknown host still reads");

    // Then the set is empty and names the host
    assert_eq!(set.host_id, "host-never-seen");
    assert!(set.scripts.is_empty());
}

#[test]
fn a_script_name_that_is_not_a_plain_file_name_is_refused_and_stores_nothing() {
    // Given an empty tddy home
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();

    // When a script is put under a path instead of a file name
    let put = store.put_launch_script(tddy_home, "host-a", "../evil.sh", "x", 1);

    // Then it is refused and the host still has no scripts
    assert!(put.is_err(), "{put:?}");
    let set = store
        .launch_scripts(tddy_home, "host-a")
        .expect("the set is read");
    assert!(set.scripts.is_empty());
}

#[test]
fn a_put_script_lands_in_the_tddy_homes_hosts_file() {
    // Given a launch scripts store over an empty tddy home
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();

    // When a script is put for a host
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "echo a", 1)
        .expect("the script is put");

    // Then it is written to hosts/launch-scripts.yaml in that tddy home
    assert_eq!(LAUNCH_SCRIPTS_FILE, "hosts/launch-scripts.yaml");
    let written = std::fs::read_to_string(LaunchScriptStore::path_in(tddy_home))
        .expect("the launch scripts file exists");
    assert!(written.contains("echo a"), "{written}");
}

#[test]
fn a_launch_scripts_file_that_does_not_parse_is_an_error_not_an_empty_set() {
    // Given a tddy home whose launch scripts file is corrupt
    let (_dir, store) = a_store();
    let tddy_home = _dir.path();
    let file = LaunchScriptStore::path_in(tddy_home);
    std::fs::create_dir_all(file.parent().expect("the hosts dir")).expect("hosts dir made");
    std::fs::write(&file, "launch_scripts: [not, {a: set").expect("corrupt file written");

    // When it is loaded, a host's scripts are read, and a script is put
    let loaded = store.load(tddy_home);
    let read = store.launch_scripts(tddy_home, "host-a");
    let put = store.put_launch_script(tddy_home, "host-a", "tddy-start-session", "x", 1);

    // Then each is an error naming the file, and the file is left as it was
    for error in [
        loaded.expect_err("load fails").to_string(),
        read.expect_err("read fails").to_string(),
        put.expect_err("put fails").to_string(),
    ] {
        assert!(error.contains("launch-scripts.yaml"), "{error}");
    }
    assert_eq!(
        std::fs::read_to_string(&file).expect("the file is still there"),
        "launch_scripts: [not, {a: set"
    );
}

#[test]
fn launch_scripts_an_older_version_left_in_a_session_roster_survive_its_rewrite_unread() {
    // Given a session roster an older version wrote, holding launch scripts
    let (_dir, launch_scripts) = a_store();
    let tddy_home = _dir.path();
    let session_dir = tddy_home.join("sessions").join("home-1");
    std::fs::create_dir_all(&session_dir).expect("the session dir is made");
    let old_scripts = "launch_scripts:\n- host_id: host-a\n  scripts:\n  - name: tddy-start-session\n    body: echo old\n    sha256: abc\n    updated_unix_ms: 1\n";
    std::fs::write(
        HostRosterStore::path_in(&session_dir),
        format!("manual: []\nremoved: []\n{old_scripts}"),
    )
    .expect("the old roster is written");

    // When the session roster is rewritten, as removing a host does
    let roster = HostRosterStore::new(Arc::new(tddy_fs_testing::DiskFs));
    roster
        .update(&session_dir, |record| {
            record.removed.push("host-b".to_string())
        })
        .expect("the roster is rewritten");

    // Then the old scripts are still in the session roster, and the host-level store does not
    // read them
    let rewritten =
        std::fs::read_to_string(HostRosterStore::path_in(&session_dir)).expect("roster read");
    assert!(rewritten.contains("echo old"), "{rewritten}");
    assert!(rewritten.contains("host-b"), "{rewritten}");
    let set = launch_scripts
        .launch_scripts(tddy_home, "host-a")
        .expect("the host-level store reads");
    assert!(set.scripts.is_empty(), "{set:?}");
}

#[test]
fn the_coder_and_ssh_examples_are_bash_probe_scripts_with_no_real_host_data() {
    // Given the shipped examples for the two target kinds
    let coder = example_launch_script(RosterHostKind::Coder).expect("a Coder example");
    let ssh = example_launch_script(RosterHostKind::Ssh).expect("an SSH example");

    // Then each is a bash script that answers --probe, and neither names a real host,
    // token or home path
    for example in [coder, ssh] {
        assert!(example.starts_with("#!/bin/bash"), "{example}");
        assert!(example.contains("--probe"), "{example}");
        assert!(!example.contains("LT-"), "{example}");
        assert!(!example.contains("/home/"), "{example}");
        assert!(!example.contains("token"), "{example}");
    }
    assert_ne!(coder, ssh);
}

#[test]
fn the_scripts_port_answers_what_the_stores_file_holds() {
    // Given a script cached for a host and a worktree script cached for a repository there
    let (dir, store) = a_store();
    let tddy_home = dir.path();
    store
        .put_launch_script(tddy_home, "host-a", "tddy-start-session", "echo a", 1)
        .expect("the host script is put");
    store
        .put_worktree_launch_script(tddy_home, "host-a", "org-repo", "setup", "echo w", 2)
        .expect("the worktree script is put");

    // When both are read through the port a launch reads them through
    let port: &dyn CachedLaunchScripts = &store;
    let through_the_port = (
        port.host_scripts(tddy_home)
            .expect("the host sets are read"),
        port.worktree_scripts(tddy_home)
            .expect("the worktree sets are read"),
    );

    // Then they are the sets the store itself loads
    let record = store.load(tddy_home).expect("the store loads");
    assert_eq!((through_the_port.0.len(), through_the_port.1.len()), (1, 1));
    assert_eq!(
        through_the_port,
        (record.launch_scripts, record.worktree_scripts)
    );
}

#[test]
fn a_daemon_host_has_no_example_and_says_so() {
    // When an example is asked for a kind with no target script
    let asked = example_launch_script(RosterHostKind::Daemon);

    // Then it is an error, never a guessed script
    assert!(asked.is_err(), "{asked:?}");
}
