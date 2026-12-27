//! Unit tests for `tddy_agent_launch::session_pointer_sweep` (`#session-isolation` 2/5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_agent_launch::session_pointer_sweep::{
    sweep_stale_session_pointers_on, StalePointerSweepReport,
};
use tddy_core::session_pointer::{SessionPointer, SessionPointerOwner, SESSION_POINTER_FILENAME};
use tddy_fs_testing::Fs;

fn an_exited_process_on_this_host() -> SessionPointerOwner {
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    child.wait().expect("reap");
    SessionPointerOwner {
        pid,
        host: SessionPointerOwner::this_process().host,
    }
}

fn a_pointer(socket: &str, owner: Option<SessionPointerOwner>) -> SessionPointer {
    SessionPointer {
        socket: Some(PathBuf::from(socket)),
        repo_dir: PathBuf::from("/srv/checkouts/repo"),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::new(),
        owner,
    }
}

fn seed_pointer(fs: &dyn tddy_fs_testing::Fs, path: &Path, pointer: &SessionPointer) {
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent).expect("create parent");
    }
    let bytes = serde_json::to_vec(pointer).expect("serialize pointer");
    fs.write_atomic(path, &bytes, None).expect("write pointer");
}

#[test]
fn dead_local_owner_pointers_are_removed_across_sessions_split_contexts_and_headless() {
    // Given — dead local-owner pointers in all three `<tddy_data_dir>` locations
    let fs = tddy_fs_testing::MemFs::new();
    let root = Path::new("/tddy-data");
    let dead = an_exited_process_on_this_host();
    let p_session = root.join("sessions/s-1").join(SESSION_POINTER_FILENAME);
    let p_split = root
        .join("sessions/s-2/context")
        .join(SESSION_POINTER_FILENAME);
    let p_headless = root.join("headless/c-1").join(SESSION_POINTER_FILENAME);

    seed_pointer(
        &fs,
        &p_session,
        &a_pointer("/run/s1.sock", Some(dead.clone())),
    );
    seed_pointer(
        &fs,
        &p_split,
        &a_pointer("/run/s2.sock", Some(dead.clone())),
    );
    seed_pointer(&fs, &p_headless, &a_pointer("/run/c1.sock", Some(dead)));

    // When
    let mut report = sweep_stale_session_pointers_on(&fs, root);
    report.removed.sort();

    // Then — all three dead pointers are removed and reported, with zero warnings
    let mut expected_removed = vec![p_headless.clone(), p_session.clone(), p_split.clone()];
    expected_removed.sort();
    assert_eq!(report.removed, expected_removed);
    assert!(report.kept.is_empty(), "kept: {:?}", report.kept);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
    assert!(fs.read_to_string(&p_session).is_err());
    assert!(fs.read_to_string(&p_split).is_err());
    assert!(fs.read_to_string(&p_headless).is_err());
}

#[test]
fn live_remote_ownerless_and_corrupt_pointers_are_preserved_while_dead_siblings_are_removed() {
    // Given — a mix of live, remote-host, ownerless, corrupt, and dead pointers under one data dir
    let fs = tddy_fs_testing::MemFs::new();
    let root = Path::new("/tddy-data");
    let dead = an_exited_process_on_this_host();
    let live = SessionPointerOwner::this_process();
    let remote = SessionPointerOwner {
        pid: dead.pid,
        host: format!("{}-remote", live.host),
    };

    let p_corrupt = root
        .join("sessions/00-corrupt")
        .join(SESSION_POINTER_FILENAME);
    let p_dead = root.join("sessions/01-dead").join(SESSION_POINTER_FILENAME);
    let p_live = root.join("sessions/02-live").join(SESSION_POINTER_FILENAME);
    let p_remote = root
        .join("sessions/03-remote")
        .join(SESSION_POINTER_FILENAME);
    let p_ownerless = root
        .join("sessions/04-ownerless")
        .join(SESSION_POINTER_FILENAME);

    fs.create_dir_all(p_corrupt.parent().unwrap()).expect("dir");
    fs.write_atomic(&p_corrupt, b"{ broken json", None)
        .expect("corrupt");
    seed_pointer(&fs, &p_dead, &a_pointer("/run/dead.sock", Some(dead)));
    seed_pointer(&fs, &p_live, &a_pointer("/run/live.sock", Some(live)));
    seed_pointer(&fs, &p_remote, &a_pointer("/run/remote.sock", Some(remote)));
    seed_pointer(&fs, &p_ownerless, &a_pointer("/run/ownerless.sock", None));

    // When
    let mut report = sweep_stale_session_pointers_on(&fs, root);
    report.kept.sort();

    // Then — dead sibling removed, the other four preserved, corrupt recorded a warning
    assert_eq!(report.removed, vec![p_dead.clone()]);
    let mut expected_kept = vec![
        p_corrupt.clone(),
        p_live.clone(),
        p_remote.clone(),
        p_ownerless.clone(),
    ];
    expected_kept.sort();
    assert_eq!(report.kept, expected_kept);
    assert_eq!(
        report.warnings.len(),
        1,
        "expected one warning for the corrupt file, got: {:?}",
        report.warnings
    );
    assert!(fs.read_to_string(&p_dead).is_err());
    assert!(fs.read_to_string(&p_corrupt).is_ok());
    assert!(fs.read_to_string(&p_live).is_ok());
    assert!(fs.read_to_string(&p_remote).is_ok());
    assert!(fs.read_to_string(&p_ownerless).is_ok());
}

#[test]
fn missing_sessions_and_headless_directories_return_an_empty_report() {
    // Given — an empty data dir with neither `sessions/` nor `headless/`
    let dir = tempfile::tempdir().expect("empty data dir");

    // When
    let report = sweep_stale_session_pointers_on(&tddy_fs_testing::DiskFs, dir.path());

    // Then
    assert_eq!(report, StalePointerSweepReport::default());
}
