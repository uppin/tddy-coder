//! A host's launch scripts cached on its roster entry (#host-launch 1/5): put stores the
//! body inline with its hash, get returns it, and the shipped examples carry no real-host
//! data. Feature: `docs/dev/changesets/2026-12-13-host-launch-script-store.md`

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_host_roster::{
    example_launch_script, launch_script_sha256, HostRosterStore, RosterHostKind,
};

fn a_store() -> (tempfile::TempDir, HostRosterStore) {
    let dir = tempfile::tempdir().expect("a session dir");
    let store = HostRosterStore::new(Arc::new(tddy_fs::DiskFs));
    (dir, store)
}

#[test]
fn a_put_script_is_stored_with_the_sha256_of_its_exact_bytes() {
    // Given a roster store over an empty session dir
    let (_dir, store) = a_store();
    let session_dir = _dir.path();

    // When a script is put for a host
    let stored = store
        .put_launch_script(session_dir, "host-a", "tddy-start-session", "abc", 42)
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
fn a_put_script_survives_a_new_store_over_the_same_session_dir() {
    // Given a script put for one host and another put for a second host
    let (_dir, store) = a_store();
    let session_dir = _dir.path();
    store
        .put_launch_script(session_dir, "host-a", "tddy-start-session", "echo a", 1)
        .expect("host-a's script is put");
    store
        .put_launch_script(session_dir, "host-b", "tddy-start-session", "echo b", 2)
        .expect("host-b's script is put");

    // When a new store reads the same dir, as after a daemon restart
    let reopened = HostRosterStore::new(Arc::new(tddy_fs::DiskFs));
    let for_a = reopened
        .launch_scripts(session_dir, "host-a")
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
    let session_dir = _dir.path();
    store
        .put_launch_script(session_dir, "host-a", "tddy-start-session", "old", 1)
        .expect("the first script is put");
    store
        .put_launch_script(session_dir, "host-a", "extra.sh", "keep", 1)
        .expect("the second script is put");

    // When the first is put again with a new body
    store
        .put_launch_script(session_dir, "host-a", "tddy-start-session", "new", 9)
        .expect("the replacement is put");

    // Then the set holds the new body once, and the other script untouched
    let set = store
        .launch_scripts(session_dir, "host-a")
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
    // Given an empty roster
    let (_dir, store) = a_store();

    // When its scripts are read
    let set = store
        .launch_scripts(_dir.path(), "host-never-seen")
        .expect("an unknown host still reads");

    // Then the set is empty and names the host
    assert_eq!(set.host_id, "host-never-seen");
    assert!(set.scripts.is_empty());
}

#[test]
fn a_script_name_that_is_not_a_plain_file_name_is_refused_and_stores_nothing() {
    // Given an empty roster
    let (_dir, store) = a_store();
    let session_dir = _dir.path();

    // When a script is put under a path instead of a file name
    let put = store.put_launch_script(session_dir, "host-a", "../evil.sh", "x", 1);

    // Then it is refused and the host still has no scripts
    assert!(put.is_err(), "{put:?}");
    let set = store
        .launch_scripts(session_dir, "host-a")
        .expect("the set is read");
    assert!(set.scripts.is_empty());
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
fn a_daemon_host_has_no_example_and_says_so() {
    // When an example is asked for a kind with no target script
    let asked = example_launch_script(RosterHostKind::Daemon);

    // Then it is an error, never a guessed script
    assert!(asked.is_err(), "{asked:?}");
}
