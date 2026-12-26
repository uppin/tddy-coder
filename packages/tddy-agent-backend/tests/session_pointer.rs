//! The session pointer's owner (`#agent-tools 21/28`): a backend does not overwrite a pointer that
//! another live session holds, and still replaces one its owner left behind.
//!
//! Changeset: `docs/dev/changesets/2026-11-07-session-pointer-ownership.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_agent_backend::session_pointer::{
    prepend_path_entry, read_session_pointer_on, write_session_tools_wrapper_on, SessionPointer,
    SessionPointerHeld, SessionPointerOwner, SESSION_POINTER_FILENAME, SESSION_TOOLS_BIN_SUBDIR,
};
use tddy_agent_backend::turn_files::TurnFiles;

const FIRST_SOCKET: &str = "/run/tddy/first-session.sock";
const SECOND_SOCKET: &str = "/run/tddy/second-session.sock";

/// A git checkout two headless sessions both run their agents in.
fn a_checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("checkout");
    let status = tddy_workspace_bins::git_stub::command()
        .args(["init", "-q"])
        .current_dir(dir.path())
        .status()
        .expect("git runs");
    assert!(status.success(), "git init");
    dir
}

/// The pointer of the session serving `socket` in `checkout`, owned by `owner`.
fn a_pointer(checkout: &Path, socket: &str, owner: Option<SessionPointerOwner>) -> SessionPointer {
    SessionPointer {
        socket: Some(PathBuf::from(socket)),
        repo_dir: checkout.to_path_buf(),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::new(),
        owner,
    }
}

/// A process on this host that has exited and been reaped.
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

/// A session directory under `<tddy_home>`: where turns write their pointer, never the checkout.
fn a_session_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("session dir")
}

/// The turn files of one turn that wrote `pointer` in `session_dir`, kept for as long as the value is.
fn a_turn_holding(session_dir: &Path, pointer: &SessionPointer) -> TurnFiles {
    let mut turn = TurnFiles::new(tddy_fs_testing::disk_fs());
    turn.write_session_pointer(session_dir, pointer)
        .expect("the first session's pointer is written");
    turn
}

/// The pointer in `session_dir`, as the session's wrapper reaches it.
fn the_pointer_found_in(session_dir: &Path) -> Option<SessionPointer> {
    read_session_pointer_on(
        &tddy_fs_testing::DiskFs,
        &session_dir.join(SESSION_POINTER_FILENAME),
    )
    .expect("the pointer is readable")
}

#[test]
fn a_held_pointer_for_another_session_is_not_overwritten() {
    // Given — a session whose owner (this process) is alive holds the session dir's pointer
    let session_dir = a_session_dir();
    let held = a_pointer(
        session_dir.path(),
        FIRST_SOCKET,
        Some(SessionPointerOwner::this_process()),
    );
    let _first_turn = a_turn_holding(session_dir.path(), &held);

    // When — a second session's turn starts in the same session dir
    let mut second_turn = TurnFiles::new(tddy_fs_testing::disk_fs());
    let refused = second_turn.write_session_pointer(
        session_dir.path(),
        &a_pointer(
            session_dir.path(),
            SECOND_SOCKET,
            Some(SessionPointerOwner::this_process()),
        ),
    );

    // Then — refused, naming the holder, and the first session's pointer is untouched
    assert_eq!(
        (
            refused.map_err(|e| e.to_string()),
            the_pointer_found_in(session_dir.path())
        ),
        (
            Err(SessionPointerHeld {
                path: session_dir.path().join(SESSION_POINTER_FILENAME),
                socket: Some(PathBuf::from(FIRST_SOCKET)),
                owner: SessionPointerOwner::this_process(),
            }
            .to_string()),
            Some(held)
        )
    );
}

#[test]
fn a_pointer_whose_owner_is_gone_is_replaced_by_the_next_session() {
    // Given — a pointer a crashed daemon left: its owner has exited
    let session_dir = a_session_dir();
    let stale = a_pointer(
        session_dir.path(),
        FIRST_SOCKET,
        Some(an_exited_process_on_this_host()),
    );
    std::fs::write(
        session_dir.path().join(SESSION_POINTER_FILENAME),
        serde_json::to_vec(&stale).expect("encode"),
    )
    .expect("the stale pointer");
    let next = a_pointer(
        session_dir.path(),
        SECOND_SOCKET,
        Some(SessionPointerOwner::this_process()),
    );

    // When
    let mut turn = TurnFiles::new(tddy_fs_testing::disk_fs());
    let written = turn.write_session_pointer(session_dir.path(), &next);

    // Then
    assert_eq!(
        (
            written.map_err(|e| e.to_string()),
            the_pointer_found_in(session_dir.path())
        ),
        (Ok(()), Some(next))
    );
}

#[test]
fn the_same_sessions_pointer_is_replaced_on_its_next_turn() {
    // Given — the pointer this session's previous turn left
    let session_dir = a_session_dir();
    let previous = a_pointer(
        session_dir.path(),
        FIRST_SOCKET,
        Some(SessionPointerOwner::this_process()),
    );
    let _previous_turn = a_turn_holding(session_dir.path(), &previous);
    let mut again = previous.clone();
    again.session_dir = Some(PathBuf::from("/var/tddy/sessions/first"));

    // When
    let mut turn = TurnFiles::new(tddy_fs_testing::disk_fs());
    let written = turn.write_session_pointer(session_dir.path(), &again);

    // Then
    assert_eq!(
        (
            written.map_err(|e| e.to_string()),
            the_pointer_found_in(session_dir.path())
        ),
        (Ok(()), Some(again))
    );
}

#[test]
fn a_pointer_without_an_owner_is_written_and_read_without_the_field() {
    // Given — what an older daemon wrote, and an owner-less pointer this one writes
    let older = r#"{"socket":"/run/tddy/older.sock","repo_dir":"/srv/checkouts/app"}"#;
    let ownerless = a_pointer(Path::new("/srv/checkouts/app"), FIRST_SOCKET, None);

    // When
    let read: SessionPointer = serde_json::from_str(older).expect("an older pointer parses");
    let written = serde_json::to_value(&ownerless).expect("encode");

    // Then
    assert_eq!((read.owner, written.get("owner")), (None, None));
}

#[test]
fn read_session_pointer_reads_a_valid_pointer_file_directly() {
    // Given — a valid session pointer stored at `<session_dir>/session.json`
    let dir = tempfile::tempdir().expect("session dir");
    let path = dir.path().join(SESSION_POINTER_FILENAME);
    let expected = a_pointer(
        dir.path(),
        FIRST_SOCKET,
        Some(SessionPointerOwner::this_process()),
    );
    std::fs::write(&path, serde_json::to_vec(&expected).expect("encode")).expect("write pointer");

    // When
    let read = read_session_pointer_on(&tddy_fs_testing::DiskFs, &path);

    // Then
    assert_eq!(read, Ok(Some(expected)));
}

#[test]
fn read_session_pointer_returns_none_when_the_file_does_not_exist() {
    // Given — a path that does not exist
    let dir = tempfile::tempdir().expect("session dir");
    let missing = dir.path().join(SESSION_POINTER_FILENAME);

    // When
    let read = read_session_pointer_on(&tddy_fs_testing::DiskFs, &missing);

    // Then
    assert_eq!(read, Ok(None));
}

#[test]
fn read_session_pointer_returns_an_error_naming_the_file_when_json_is_invalid() {
    // Given — a corrupt JSON file at the exact pointer path
    let dir = tempfile::tempdir().expect("session dir");
    let path = dir.path().join(SESSION_POINTER_FILENAME);
    std::fs::write(&path, "{ not valid json").expect("write corrupt pointer");

    // When
    let error = read_session_pointer_on(&tddy_fs_testing::DiskFs, &path)
        .expect_err("corrupt pointer must fail");

    // Then
    assert_eq!(error.path, path);
    assert!(
        !error.reason.contains("not implemented"),
        "expected a JSON parse error, got: {}",
        error.reason
    );
}

#[cfg(unix)]
#[test]
fn write_session_tools_wrapper_creates_an_executable_quoted_wrapper_and_prepends_path() {
    use std::os::unix::fs::PermissionsExt;

    // Given — a session dir whose path contains a space and an apostrophe, plus a target binary
    // path with spaces
    let root = tempfile::tempdir().expect("tempdir");
    let session_dir = root.path().join("session 'alpha' dir");
    let bin_dir = session_dir.join(SESSION_TOOLS_BIN_SUBDIR);
    let real_bin = root.path().join("bin with space/tddy-tools");
    let pointer_path = session_dir.join(SESSION_POINTER_FILENAME);

    // When — writing the wrapper and prepending `bin_dir` to both an existing and empty env
    let wrapper = write_session_tools_wrapper_on(
        &tddy_fs_testing::DiskFs,
        &bin_dir,
        &real_bin,
        &pointer_path,
    )
    .expect("wrapper script is written");
    let mut existing_env = vec![("PATH".to_string(), "/usr/bin:/bin".to_string())];
    prepend_path_entry(&mut existing_env, &bin_dir);
    let mut empty_env = Vec::new();
    prepend_path_entry(&mut empty_env, &bin_dir);

    // Then — `<bin_dir>/tddy-tools` is executable (`0755`), safely single-quotes both paths,
    // forwards `"$@"`, and `prepend_path_entry` places `bin_dir` first
    assert_eq!(wrapper, bin_dir.join("tddy-tools"));
    let mode = std::fs::metadata(&wrapper)
        .expect("wrapper metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o755);
    let body = std::fs::read_to_string(&wrapper).expect("read wrapper");
    assert!(
        body.starts_with("#!/bin/sh\n"),
        "wrapper must start with #!/bin/sh, got: {body:?}"
    );
    assert!(
        body.contains("--session-file"),
        "wrapper must pass --session-file, got: {body:?}"
    );
    assert!(
        body.contains("\"$@\""),
        "wrapper must forward arguments with \"$@\", got: {body:?}"
    );
    assert_eq!(
        existing_env,
        vec![(
            "PATH".to_string(),
            format!("{}:/usr/bin:/bin", bin_dir.display())
        )]
    );
    assert_eq!(
        empty_env,
        vec![("PATH".to_string(), bin_dir.display().to_string())]
    );
}

#[test]
fn turn_files_writes_session_pointer_into_the_session_dir_and_leaves_the_repo_untouched() {
    // Given — a git checkout and a separate non-git session directory under `<tddy_home>`
    let checkout = a_checkout();
    let session_dir = tempfile::tempdir().expect("session dir");
    let exclude_path = checkout.path().join(".git/info/exclude");
    let exclude_before = std::fs::read_to_string(&exclude_path).unwrap_or_default();
    let mut pointer = a_pointer(
        checkout.path(),
        FIRST_SOCKET,
        Some(SessionPointerOwner::this_process()),
    );
    pointer.session_dir = Some(session_dir.path().to_path_buf());

    // When — a headless turn writes its session pointer into `session_dir` and then ends
    let pointer_path = session_dir.path().join(SESSION_POINTER_FILENAME);
    {
        let mut turn = TurnFiles::new(tddy_fs_testing::disk_fs());
        turn.write_session_pointer(session_dir.path(), &pointer)
            .expect("write session pointer into session_dir");

        // Then — `<session_dir>/session.json` exists, `<checkout>/.tddy/session.json` does NOT,
        // and `.git/info/exclude` is untouched
        assert!(
            pointer_path.exists(),
            "expected pointer at {}",
            pointer_path.display()
        );
        assert!(
            !checkout.path().join(".tddy/session.json").exists(),
            "repo must never receive .tddy/session.json"
        );
        let exclude_during = std::fs::read_to_string(&exclude_path).unwrap_or_default();
        assert_eq!(exclude_during, exclude_before);
    }

    // And dropping `TurnFiles` removes `<session_dir>/session.json`
    assert!(
        !pointer_path.exists(),
        "dropping TurnFiles must remove {}",
        pointer_path.display()
    );
}
