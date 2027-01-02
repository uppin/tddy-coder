//! Unit: the order a `tddy-tools` process finds its session in (`#agent-tools 15/19`) — an
//! explicit `--socket`, then an explicit `--session-file`, then the session-naming environment —
//! and the error that names all three when none does. A `.tddy/session.json` at or above the cwd
//! is never consulted (`#session-isolation` 4/5).
//!
//! Changeset: `docs/dev/changesets/2026-11-05-agent-tools-headless-driver.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_agent_backend_session_pointer::{SessionPointerOwner, SESSION_POINTER_FILENAME};
use tddy_tools::session_source::{
    resolve_session, resolve_session_with_file, ResolvedSession, SessionNotFound, SessionSource,
    UnreadablePointerCause,
};

/// A worktree holding a session pointer at its root, and a directory nested below it.
struct AWorktree {
    dir: tempfile::TempDir,
}

fn a_worktree_with_a_pointer() -> AWorktree {
    let dir = tempfile::tempdir().expect("worktree");
    std::fs::create_dir_all(dir.path().join(".tddy")).expect(".tddy");
    std::fs::create_dir_all(dir.path().join("crates/app/src")).expect("nested");
    std::fs::write(
        dir.path().join(".tddy/session.json"),
        serde_json::json!({
            "socket": "/run/tddy/from-pointer.sock",
            "repo_dir": "/srv/checkouts/app",
            "session_dir": "/var/tddy/sessions/s1",
            "remote": { "TDDY_REMOTE_SESSION_ID": "remote-1" },
        })
        .to_string(),
    )
    .expect("pointer");
    AWorktree { dir }
}

fn a_worktree_without_a_pointer() -> AWorktree {
    let dir = tempfile::tempdir().expect("worktree");
    std::fs::create_dir_all(dir.path().join("crates/app/src")).expect("nested");
    AWorktree { dir }
}

impl AWorktree {
    fn nested(&self) -> PathBuf {
        self.dir.path().join("crates/app/src")
    }

    fn pointer(&self) -> PathBuf {
        self.dir.path().join(".tddy/session.json")
    }
}

/// An environment with only `vars`.
fn an_env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let vars: BTreeMap<String, String> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    move |name| vars.get(name).cloned()
}

#[test]
fn an_explicit_socket_wins_over_the_pointer_and_the_environment() {
    // Given
    let worktree = a_worktree_with_a_pointer();
    let env = an_env(&[("TDDY_SOCKET", "/run/tddy/from-env.sock")]);

    // When
    let session = resolve_session(
        &tddy_fs_testing::DiskFs,
        Some(Path::new("/run/tddy/from-arg.sock")),
        &worktree.nested(),
        &env,
    );

    // Then
    assert_eq!(
        session,
        Ok(ResolvedSession {
            socket: Some(PathBuf::from("/run/tddy/from-arg.sock")),
            repo_dir: None,
            session_dir: None,
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Arg,
        })
    );
}

#[test]
fn the_environment_wins_over_the_pointer_above_the_cwd() {
    // Given
    let worktree = a_worktree_with_a_pointer();
    let env = an_env(&[("TDDY_SOCKET", "/run/tddy/from-env.sock")]);

    // When
    let session = resolve_session(&tddy_fs_testing::DiskFs, None, &worktree.nested(), &env);

    // Then
    assert_eq!(
        session,
        Ok(ResolvedSession {
            socket: Some(PathBuf::from("/run/tddy/from-env.sock")),
            repo_dir: None,
            session_dir: None,
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Env,
        })
    );
}

#[test]
fn the_environment_is_read_only_when_no_argument_or_pointer_names_a_session() {
    // Given
    let worktree = a_worktree_without_a_pointer();
    let env = an_env(&[
        ("TDDY_SOCKET", "/run/tddy/from-env.sock"),
        ("TDDY_SESSION_DIR", "/var/tddy/sessions/s2"),
    ]);

    // When
    let session = resolve_session(&tddy_fs_testing::DiskFs, None, &worktree.nested(), &env);

    // Then
    assert_eq!(
        session,
        Ok(ResolvedSession {
            socket: Some(PathBuf::from("/run/tddy/from-env.sock")),
            repo_dir: None,
            session_dir: Some(PathBuf::from("/var/tddy/sessions/s2")),
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Env,
        })
    );
}

#[test]
fn no_session_anywhere_is_an_error_naming_all_three_sources() {
    // Given
    let worktree = a_worktree_without_a_pointer();

    // When
    let missing = resolve_session(
        &tddy_fs_testing::DiskFs,
        None,
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        missing.map_err(|e| e.to_string()),
        Err(format!(
            "no session to report to: pass --socket <path> or --session-file <path>, or set one \
             of TDDY_REMOTE_SESSION_ID, TDDY_REMOTE_DAEMON_SOCKET, TDDY_SANDBOX_TOOL_IPC, \
             TDDY_SESSION_ID, TDDY_SOCKET (from {})",
            worktree.nested().display()
        ))
    );
}

#[test]
fn a_pointer_that_does_not_parse_is_ignored_in_the_worktree_but_an_error_as_the_session_file() {
    // Given — a broken `.tddy/session.json` in the worktree above cwd, and a broken explicit
    // session file under `<tddy_home>`
    let worktree = a_worktree_without_a_pointer();
    std::fs::create_dir_all(worktree.dir.path().join(".tddy")).expect(".tddy");
    std::fs::write(worktree.pointer(), "not json").expect("a broken pointer");
    let home = tempfile::tempdir().expect("tddy home");
    let explicit_file = home.path().join(SESSION_POINTER_FILENAME);
    std::fs::write(&explicit_file, "not json").expect("a broken session file");

    // When
    let from_cwd = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &an_env(&[]),
    );
    let from_file = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then — the worktree file is never consulted; the explicit one fails naming itself
    assert_eq!(
        from_cwd,
        Err(SessionNotFound::Nowhere {
            cwd: worktree.nested(),
        })
    );
    assert_eq!(
        from_file.map_err(|e| match e {
            SessionNotFound::UnreadablePointer { path, .. } => Some(path),
            SessionNotFound::Nowhere { .. } => None,
        }),
        Err(Some(explicit_file))
    );
}

#[test]
fn a_pointers_notify_map_sets_only_the_names_tddy_tools_notify_reads() {
    // Given — a pointer naming the notify session, and a name notify does not read
    let session = ResolvedSession {
        socket: None,
        repo_dir: Some(PathBuf::from("/srv/checkouts/app")),
        session_dir: None,
        remote: BTreeMap::new(),
        notify: BTreeMap::from([
            ("TDDY_SESSION_ID".to_string(), "s1".to_string()),
            ("PATH".to_string(), "/planted".to_string()),
        ]),
        source: SessionSource::Env,
    };

    // When
    let env = tddy_tools::session_source::session_environment(&session);

    // Then — no socket is adopted, and PATH is not
    assert_eq!(
        env,
        vec![
            (
                "TDDY_REPO_DIR".to_string(),
                "/srv/checkouts/app".to_string()
            ),
            ("TDDY_SESSION_ID".to_string(), "s1".to_string()),
        ]
    );
}

// --- `#agent-tools 21/28`: an owned pointer is refused once its owner or its socket is gone ---

/// A worktree whose pointer names `socket` and is owned by `owner`, if anyone.
fn a_worktree_with_an_owned_pointer(
    socket: &Path,
    owner: Option<SessionPointerOwner>,
) -> AWorktree {
    let worktree = a_worktree_without_a_pointer();
    std::fs::create_dir_all(worktree.dir.path().join(".tddy")).expect(".tddy");
    let mut pointer = serde_json::json!({
        "socket": socket,
        "repo_dir": "/srv/checkouts/app",
    });
    if let Some(owner) = owner {
        pointer["owner"] = serde_json::json!({ "pid": owner.pid, "host": owner.host });
    }
    std::fs::write(worktree.pointer(), pointer.to_string()).expect("pointer");
    worktree
}

/// An explicit session pointer under `<tddy_home>` naming `socket` and owned by `owner`, if
/// anyone: the only pointer `resolve_session_with_file` reads (`#session-isolation` 4/5).
fn an_explicit_pointer_file(
    socket: &Path,
    owner: Option<SessionPointerOwner>,
) -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir().expect("tddy home");
    let file = home.path().join(SESSION_POINTER_FILENAME);
    let mut pointer = serde_json::json!({
        "socket": socket,
        "repo_dir": "/srv/checkouts/app",
    });
    if let Some(owner) = owner {
        pointer["owner"] = serde_json::json!({ "pid": owner.pid, "host": owner.host });
    }
    std::fs::write(&file, pointer.to_string()).expect("pointer");
    (home, file)
}

/// A socket that exists: a listener bound in its own directory, kept for as long as the value is.
struct ALiveSocket {
    dir: tempfile::TempDir,
    _listener: std::os::unix::net::UnixListener,
}

fn a_live_socket() -> ALiveSocket {
    let dir = tempfile::tempdir().expect("socket dir");
    let listener = std::os::unix::net::UnixListener::bind(dir.path().join("s.sock")).expect("bind");
    ALiveSocket {
        dir,
        _listener: listener,
    }
}

impl ALiveSocket {
    fn path(&self) -> PathBuf {
        self.dir.path().join("s.sock")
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

/// An owner on an ssh target: a pid this host knows nothing of.
fn an_owner_on_another_host() -> SessionPointerOwner {
    SessionPointerOwner {
        pid: an_exited_process_on_this_host().pid,
        host: "buildbox.example".to_string(),
    }
}

#[test]
fn a_pointer_whose_owner_is_gone_is_an_error_naming_the_pointer() {
    // Given — an explicit session file whose socket is still there, owned by a process here that
    // has exited (a `.tddy/session.json` above cwd stays unread, whatever it names)
    let socket = a_live_socket();
    let gone = an_exited_process_on_this_host();
    let worktree = a_worktree_with_an_owned_pointer(&socket.path(), Some(gone.clone()));
    let (_home, explicit_file) = an_explicit_pointer_file(&socket.path(), Some(gone.clone()));

    // When
    let from_cwd = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &an_env(&[]),
    );
    let refused = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then — the worktree pointer is ignored; the explicit one is refused naming the pointer
    let message = format!(
        "the session pointer {} could not be read: the session that wrote it (pid {} on {}) is \
         no longer running",
        explicit_file.display(),
        gone.pid,
        gone.host
    );
    assert_eq!(
        from_cwd,
        Err(SessionNotFound::Nowhere {
            cwd: worktree.nested(),
        })
    );
    assert_eq!(
        refused.map_err(|e| (e.to_string(), e)),
        Err((
            message,
            SessionNotFound::UnreadablePointer {
                path: explicit_file,
                cause: UnreadablePointerCause::OwnerGone { owner: gone },
            }
        ))
    );
}

#[test]
fn a_pointer_naming_a_missing_socket_is_an_error_but_an_explicit_socket_is_not_prechecked() {
    // Given — an explicit session file owned by this (live) process, naming a socket that does
    // not exist
    let missing = PathBuf::from("/run/tddy/no-such-session.sock");
    let (_home, explicit_file) =
        an_explicit_pointer_file(&missing, Some(SessionPointerOwner::this_process()));

    // When
    let worktree = a_worktree_without_a_pointer();
    let through_the_pointer = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );
    let through_the_argument = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        Some(&missing),
        None,
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        (
            through_the_pointer,
            through_the_argument.map(|session| session.source)
        ),
        (
            Err(SessionNotFound::UnreadablePointer {
                path: explicit_file,
                cause: UnreadablePointerCause::SocketMissing { socket: missing },
            }),
            Ok(SessionSource::Arg)
        )
    );
}

#[test]
fn a_pointer_without_an_owner_still_resolves() {
    // Given — an explicit session file an older daemon wrote: no owner, and a socket this host
    // does not have
    let socket = PathBuf::from("/run/tddy/older-daemon.sock");
    let (_home, explicit_file) = an_explicit_pointer_file(&socket, None);

    // When
    let worktree = a_worktree_without_a_pointer();
    let session = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        session.map(|session| (session.socket, session.source)),
        Ok((Some(socket), SessionSource::PointerFile(explicit_file)))
    );
}

#[test]
fn a_pointer_owned_on_another_host_is_resolved_without_checking_its_pid_or_socket() {
    // Given — an ssh target's explicit session file: its owner's pid and its socket path are that
    // host's
    let socket = PathBuf::from("/run/tddy/on-the-target.sock");
    let (_home, explicit_file) =
        an_explicit_pointer_file(&socket, Some(an_owner_on_another_host()));

    // When
    let worktree = a_worktree_without_a_pointer();
    let session = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        session.map(|session| (session.socket, session.source)),
        Ok((Some(socket), SessionSource::PointerFile(explicit_file)))
    );
}

// --- `#session-isolation` 1/5: explicit `--session-file` and env-first session resolution ---

#[test]
fn remote_session_id_in_env_resolves_from_env_even_when_a_dead_owner_pointer_sits_above_cwd() {
    // Given — a dead-owner pointer above cwd, and an MCP server environment naming its own session
    let socket = a_live_socket();
    let gone = an_exited_process_on_this_host();
    let worktree = a_worktree_with_an_owned_pointer(&socket.path(), Some(gone));
    let env = an_env(&[
        ("TDDY_REMOTE_SESSION_ID", "01a242ac-home"),
        ("TDDY_REMOTE_DAEMON_SOCKET", "/tmp/daemon.sock"),
    ]);

    // When
    let session = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &env,
    );

    // Then — resolved from the environment without touching the dead pointer or adopting foreign fields
    assert_eq!(
        session,
        Ok(ResolvedSession {
            socket: None,
            repo_dir: None,
            session_dir: None,
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Env,
        })
    );
}

#[test]
fn sandbox_ipc_and_notify_session_id_in_env_skip_any_pointer_above_cwd() {
    // Given — a broken (unparsable) pointer above cwd
    let worktree = a_worktree_without_a_pointer();
    std::fs::create_dir_all(worktree.dir.path().join(".tddy")).expect(".tddy");
    std::fs::write(worktree.pointer(), "corrupt json").expect("broken pointer");
    let sandbox_env = an_env(&[("TDDY_SANDBOX_TOOL_IPC", "/tmp/sandbox.sock")]);
    let notify_env = an_env(&[("TDDY_SESSION_ID", "01a242ac-notify")]);

    // When
    let from_sandbox = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &sandbox_env,
    );
    let from_notify = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &notify_env,
    );

    // Then — both resolve from the environment without consulting the broken pointer
    assert_eq!(
        (
            from_sandbox.map(|s| s.source),
            from_notify.map(|s| s.source)
        ),
        (Ok(SessionSource::Env), Ok(SessionSource::Env))
    );
}

#[test]
fn socket_in_env_wins_over_a_pointer_above_cwd_without_adopting_pointer_fields() {
    // Given — a live pointer above cwd and `TDDY_SOCKET` set explicitly in the environment
    let worktree = a_worktree_with_a_pointer();
    let env = an_env(&[
        ("TDDY_SOCKET", "/run/tddy/from-env.sock"),
        ("TDDY_SESSION_DIR", "/var/tddy/sessions/from-env"),
    ]);

    // When
    let session = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &env,
    );

    // Then — the environment wins and does not import the pointer's `repo_dir` or `remote`
    assert_eq!(
        session,
        Ok(ResolvedSession {
            socket: Some(PathBuf::from("/run/tddy/from-env.sock")),
            repo_dir: None,
            session_dir: Some(PathBuf::from("/var/tddy/sessions/from-env")),
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Env,
        })
    );
}

#[test]
fn whitespace_only_remote_env_is_treated_as_unset() {
    // Given — no pointer and whitespace-only session env variables
    let worktree = a_worktree_without_a_pointer();
    let env = an_env(&[("TDDY_REMOTE_SESSION_ID", "   "), ("TDDY_SOCKET", "\t ")]);

    // When
    let result = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &env,
    );

    // Then — treated as unset, returning `Nowhere`
    assert_eq!(
        result,
        Err(SessionNotFound::Nowhere {
            cwd: worktree.nested(),
        })
    );
}

#[test]
fn explicit_session_file_reads_that_pointer_directly_without_walking_cwd() {
    // Given — a valid session pointer outside cwd, and a broken pointer inside cwd
    let live_socket = a_live_socket();
    let owner = SessionPointerOwner::this_process();
    let home = tempfile::tempdir().expect("tddy home");
    let explicit_file = home.path().join(SESSION_POINTER_FILENAME);
    std::fs::write(
        &explicit_file,
        serde_json::json!({
            "socket": live_socket.path().to_string_lossy(),
            "repo_dir": "/srv/checkouts/explicit",
            "session_dir": "/var/tddy/sessions/explicit",
            "owner": { "pid": owner.pid, "host": owner.host },
        })
        .to_string(),
    )
    .expect("explicit pointer");
    let worktree = a_worktree_without_a_pointer();
    std::fs::create_dir_all(worktree.dir.path().join(".tddy")).expect(".tddy");
    std::fs::write(worktree.pointer(), "not json").expect("broken cwd pointer");

    // When
    let resolved = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        resolved,
        Ok(ResolvedSession {
            socket: Some(live_socket.path()),
            repo_dir: Some(PathBuf::from("/srv/checkouts/explicit")),
            session_dir: Some(PathBuf::from("/var/tddy/sessions/explicit")),
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::PointerFile(explicit_file),
        })
    );
}

#[test]
fn explicit_session_file_whose_owner_is_gone_is_an_owner_gone_error() {
    // Given — an explicit session file owned by an exited process on this host
    let socket = a_live_socket();
    let gone = an_exited_process_on_this_host();
    let home = tempfile::tempdir().expect("tddy home");
    let explicit_file = home.path().join(SESSION_POINTER_FILENAME);
    std::fs::write(
        &explicit_file,
        serde_json::json!({
            "socket": socket.path().to_string_lossy(),
            "repo_dir": "/srv/checkouts/app",
            "owner": { "pid": gone.pid, "host": gone.host },
        })
        .to_string(),
    )
    .expect("stale explicit pointer");

    // When
    let refused = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&explicit_file),
        home.path(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        refused,
        Err(SessionNotFound::UnreadablePointer {
            path: explicit_file,
            cause: UnreadablePointerCause::OwnerGone { owner: gone },
        })
    );
}

#[test]
fn explicit_session_file_that_does_not_exist_is_an_invalid_pointer_error() {
    // Given — a path that does not exist
    let home = tempfile::tempdir().expect("tddy home");
    let missing_file = home.path().join(SESSION_POINTER_FILENAME);

    // When
    let refused = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        Some(&missing_file),
        home.path(),
        &an_env(&[]),
    );

    // Then
    assert_eq!(
        refused,
        Err(SessionNotFound::UnreadablePointer {
            path: missing_file,
            cause: UnreadablePointerCause::Invalid("the file does not exist".to_string()),
        })
    );
}

// --- `#session-isolation` 4/5: upward `.tddy/session.json` walk removed ---

#[test]
fn resolve_session_with_file_never_walks_upward_for_a_dot_tddy_session_json() {
    // Given — a valid `.tddy/session.json` planted in the parent worktree, with no `--socket`,
    // no `--session-file`, and no session-naming env var
    let worktree = a_worktree_with_a_pointer();

    // When
    let result = resolve_session_with_file(
        &tddy_fs_testing::DiskFs,
        None,
        None,
        &worktree.nested(),
        &an_env(&[]),
    );

    // Then — returns `Nowhere` without consulting `.tddy/session.json`
    assert!(
        matches!(result, Err(SessionNotFound::Nowhere { .. })),
        "expected SessionNotFound::Nowhere when no flag/env is set, got: {result:?}"
    );
}
