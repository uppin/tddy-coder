//! The CLI session pointer: what it carries, where it is written, and when it goes.

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tddy_core::session_pointer::{
    read_session_pointer_on, SessionPointer, SessionPointerOwner, SESSION_POINTER_FILENAME,
};

use super::{
    place_session_pointer, record_remote_owner, remote_agent_pid_file, remove_placed_pointer,
    removing_session_pointer_on_exit, session_pointer_of, PlacedSessionPointer, PointerHost,
    PointerPlacement,
};

const SOCKET: &str = "/run/tddy/managed.sock";
const SESSION_DIR: &str = "/var/tddy/sessions/s1";

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn the_managed_tool_server_env(worktree: &Path) -> Vec<(String, String)> {
    pairs(&[
        ("TDDY_SOCKET", SOCKET),
        ("TDDY_SESSION_DIR", SESSION_DIR),
        ("TDDY_REPO_DIR", &worktree.to_string_lossy()),
    ])
}

fn the_notify_env() -> Vec<(String, String)> {
    pairs(&[
        ("TDDY_SESSION_ID", "s1"),
        ("TDDY_HOOK_TOKEN", "the-hook-token"),
    ])
}

fn a_checkout() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let status = tddy_workspace_bins::git_stub::git_program()
        .command()
        .args(["init", "-q"])
        .arg(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    dir
}

fn the_pointer_in(worktree: &Path) -> SessionPointer {
    session_pointer_of(
        &the_managed_tool_server_env(worktree),
        the_notify_env(),
        worktree,
    )
    .expect("a managed, notifying session has a pointer")
}

const REAL_TDDY_TOOLS: &str = "/opt/tddy/tddy-tools";

/// A session's directory under `<tddy_home>`, and how a launch names it for placement.
fn a_session_placement(session_dir: &Path) -> PointerPlacement<'_> {
    PointerPlacement {
        session_dir,
        session_id: "s1",
        real_tddy_tools: Path::new(REAL_TDDY_TOOLS),
    }
}

#[test]
fn the_pointer_carries_the_managed_socket_and_the_notify_session() {
    // Given
    let worktree = PathBuf::from("/srv/worktrees/s1");

    // When
    let pointer = the_pointer_in(&worktree);

    // Then
    assert_eq!(
        pointer,
        SessionPointer {
            socket: Some(PathBuf::from(SOCKET)),
            repo_dir: worktree,
            session_dir: Some(PathBuf::from(SESSION_DIR)),
            remote: BTreeMap::new(),
            notify: the_notify_env().into_iter().collect(),
            owner: Some(SessionPointerOwner::this_process()),
        }
    );
}

#[test]
fn a_notify_only_session_points_at_no_socket_and_a_session_with_neither_has_no_pointer() {
    // Given
    let worktree = Path::new("/srv/worktrees/s1");

    // When
    let notify_only = session_pointer_of(&[], the_notify_env(), worktree);
    let neither = session_pointer_of(
        &pairs(&[("TDDY_TOOLS_LOG_FILE", "/x")]),
        Vec::new(),
        worktree,
    );

    // Then
    assert_eq!(
        (
            notify_only.map(|pointer| (pointer.socket, pointer.repo_dir)),
            neither
        ),
        (Some((None, worktree.to_path_buf())), None)
    );
}

#[tokio::test]
async fn a_placed_pointer_is_owner_only_with_its_wrapper_and_leaves_the_repo_untouched() {
    // Given — a worktree that is a checkout, and the session's own directory under `<tddy_home>`
    let checkout = a_checkout();
    let session_dir = tempfile::tempdir().unwrap();
    let pointer = the_pointer_in(checkout.path());

    // When
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &PointerHost::Local,
    )
    .await
    .expect("the pointer is written")
    .expect("a local pointer is the launch's to remove");

    // Then — the pointer and its wrapper live in the session dir, and the checkout has no
    // `.tddy/session.json` and its `info/exclude` names no pointer
    let pointer_path = session_dir.path().join(SESSION_POINTER_FILENAME);
    let wrapper = session_dir.path().join("bin/tddy-tools");
    let found = read_session_pointer_on(&tddy_fs_testing::DiskFs, &pointer_path).unwrap();
    let exclude =
        std::fs::read_to_string(checkout.path().join(".git/info/exclude")).unwrap_or_default();
    let status = tddy_workspace_bins::git_stub::git_program()
        .command()
        .arg("-C")
        .arg(checkout.path())
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .unwrap();
    assert_eq!(
        (
            found,
            std::fs::metadata(&pointer_path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            std::fs::metadata(&wrapper).unwrap().permissions().mode() & 0o777,
            std::fs::read_to_string(&wrapper).unwrap(),
            checkout.path().join(".tddy/session.json").exists(),
            exclude.contains("/.tddy/session.json"),
            String::from_utf8_lossy(&status.stdout).into_owned(),
            placed.path.clone(),
            placed.bin_dir.clone(),
        ),
        (
            Some(pointer),
            0o600,
            0o755,
            format!(
                "#!/bin/sh\nexec '{}' --session-file '{}' \"$@\"\n",
                REAL_TDDY_TOOLS,
                pointer_path.display()
            ),
            false,
            false,
            String::new(),
            pointer_path,
            Some(session_dir.path().join("bin")),
        )
    );
}

#[tokio::test]
async fn the_agents_exit_removes_the_pointer_then_runs_the_launchs_own_hook() {
    // Given
    let checkout = a_checkout();
    let session_dir = tempfile::tempdir().unwrap();
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&the_pointer_in(checkout.path())),
        &a_session_placement(session_dir.path()),
        &PointerHost::Local,
    )
    .await
    .unwrap();
    let ran = Arc::new(Mutex::new(false));
    let ran_by_hook = Arc::clone(&ran);
    let own: tddy_cli_sessions::cli_session_manager::ExitHook = Box::new(move |_| {
        Box::pin(async move {
            *ran_by_hook.lock().unwrap() = true;
        })
    });

    // When
    let hook = removing_session_pointer_on_exit(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        Some(own),
        placed.clone(),
        false,
    )
    .expect("an exit hook");
    hook(Arc::new(Mutex::new(
        tddy_task_terminal::TerminalCapture::new(),
    )))
    .await;

    // Then — the session file is gone (the wrapper stays for the resume), and the hook ran
    assert_eq!(
        (
            placed.as_ref().unwrap().path.exists(),
            session_dir.path().join("bin/tddy-tools").exists(),
            *ran.lock().unwrap()
        ),
        (false, true, true)
    );
}

#[test]
fn a_tmux_agent_without_an_exit_hook_is_given_none_for_the_pointer() {
    // Given — an agent in tmux whose launch has no exit hook: a hook would keep its pane
    let pointer = Some(PlacedSessionPointer {
        path: PathBuf::from("/var/tddy/sessions/s1/session.json"),
        bin_dir: Some(PathBuf::from("/var/tddy/sessions/s1/bin")),
        host: PointerHost::Local,
    });

    // When
    let in_tmux = removing_session_pointer_on_exit(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        None,
        pointer.clone(),
        true,
    );
    let as_pty_child = removing_session_pointer_on_exit(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        None,
        pointer,
        false,
    );

    // Then
    assert_eq!((in_tmux.is_none(), as_pty_child.is_some()), (true, true));
}

// --- `#session-isolation` 4/5: an ssh session's pointer lives under its target `$HOME` ---

const SSH_TARGET: &str = "buildbox";

/// An `ssh` stand-in that appends each invocation's arguments, one line per invocation, to
/// `invocations`, then runs the remote command here: the "target" is this host's filesystem, with
/// the target's `$HOME` sandboxed to `<dir>/home` so placements never touch the real home. The
/// target's login `PATH` is the sandbox `bin` plus the system directories: a test plants a fake
/// `tddy-tools` there when the target should have one to wrap.
///
/// Arguments are logged with `printf '%s'`, never `echo`: a remote command carries literal
/// backslash escapes (the tooling probe's `printf 'HOME=%s\n'`) that `echo` would expand into a
/// second log line, miscounting invocations and failing the bounded-connection check.
struct AStubSsh {
    dir: tempfile::TempDir,
}

fn a_stub_ssh() -> AStubSsh {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join("bin")).unwrap();
    let ssh = dir.path().join("ssh");
    std::fs::write(
        &ssh,
        format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >> '{}'\nprintf '\\n' >> '{}'\nfor last; do :; done\nHOME='{}' PATH='{}:/usr/bin:/bin' exec sh -c \"$last\"\n",
            dir.path().join("invocations").display(),
            dir.path().join("invocations").display(),
            home.display(),
            home.join("bin").display(),
        ),
    )
    .unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    AStubSsh { dir }
}

impl AStubSsh {
    fn host(&self) -> PointerHost {
        PointerHost::Ssh {
            shell: tddy_remote_shell::SshShell::through(self.dir.path().join("ssh"), SSH_TARGET),
        }
    }

    /// The target's `$HOME`: where placements land.
    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    /// Give the target a `tddy-tools` for the wrapper to exec.
    fn plant_target_tddy_tools(&self) -> PathBuf {
        let real = self.home().join("bin/tddy-tools");
        std::fs::write(&real, "#!/bin/sh\nexec echo fake-tddy-tools\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();
        real
    }

    /// Each invocation's arguments.
    fn invocations(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("invocations"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Whether every invocation ran with a connection that cannot hang, against the target.
    fn every_invocation_is_bounded(&self) -> bool {
        self.invocations().iter().all(|invocation| {
            [
                "BatchMode=yes",
                "ConnectTimeout=15",
                "ServerAliveInterval=5",
                "ServerAliveCountMax=3",
                "-- buildbox",
            ]
            .iter()
            .all(|option| invocation.contains(option))
        })
    }
}

/// `git status --porcelain` of `checkout`, untracked files included.
fn untracked_in(checkout: &Path) -> String {
    let status = tddy_workspace_bins::git_stub::git_program()
        .command()
        .arg("-C")
        .arg(checkout)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&status.stdout).into_owned()
}

/// A session directory whose `.session.yaml` records `worktree` on the ssh target.
fn a_session_recording_an_ssh_worktree(worktree: &Path) -> tempfile::TempDir {
    let sessions = tempfile::tempdir().unwrap();
    let session_dir = sessions.path().join("s1");
    std::fs::create_dir_all(&session_dir).unwrap();
    tddy_core::session_metadata::write_initial_tool_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        tddy_core::session_metadata::InitialToolSessionMetadataOpts {
            project_id: "p1".to_string(),
            repo_path: Some(worktree.to_string_lossy().into_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    let mut metadata =
        tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
    metadata.ssh_config_host = Some(SSH_TARGET.to_string());
    tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
        .unwrap();
    sessions
}

/// The name this host gives itself, as `hostname` prints it: the stub ssh's "target" is this host.
fn the_targets_hostname() -> String {
    let output = std::process::Command::new("hostname").output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// The pid the remote launch records for its agent on the target.
const REMOTE_AGENT_PID: u32 = 4242;

#[tokio::test]
async fn an_ssh_pointer_is_owner_only_with_its_wrapper_and_bounded() {
    // Given — an ssh session whose worktree is a checkout on the target, and the target's own
    // `tddy-tools`
    let target_checkout = a_checkout();
    let ssh = a_stub_ssh();
    let real = ssh.plant_target_tddy_tools();
    let pointer = the_pointer_in(target_checkout.path());
    let session_dir = tempfile::tempdir().unwrap();

    // When — the pointer is placed, the agent starts and records its pid, and its owner is recorded
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &ssh.host(),
    )
    .await
    .expect("the pointer is written on the target")
    .expect("an ssh pointer is the launch's to remove");
    let pid_file = target_checkout.path().join(remote_agent_pid_file("s1"));
    std::fs::create_dir_all(pid_file.parent().unwrap()).unwrap();
    std::fs::write(&pid_file, REMOTE_AGENT_PID.to_string()).unwrap();
    let owner = record_remote_owner(&placed, &pointer, target_checkout.path(), "s1")
        .await
        .expect("the remote agent owns the pointer");

    // Then — owned by the remote agent on the target: the pointer and its executable wrapper under
    // the target `$HOME`, owner-only, the worktree untouched, and each step one bounded ssh command
    let remote_owner = SessionPointerOwner {
        pid: REMOTE_AGENT_PID,
        host: the_targets_hostname(),
    };
    let on_the_target = ssh.home().join(".tddy/sessions/s1/session.json");
    let wrapper = ssh.home().join(".tddy/sessions/s1/bin/tddy-tools");
    assert_eq!(
        (
            owner,
            read_session_pointer_on(&tddy_fs_testing::DiskFs, &on_the_target)
                .unwrap()
                .map(|found| found.owner),
            read_session_pointer_on(&tddy_fs_testing::DiskFs, &on_the_target)
                .unwrap()
                .map(|mut found| {
                    found.owner = None;
                    found
                }),
            std::fs::metadata(&on_the_target)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            std::fs::metadata(&wrapper).unwrap().permissions().mode() & 0o777,
            std::fs::read_to_string(&wrapper).unwrap(),
            target_checkout.path().join(".tddy").exists(),
            untracked_in(target_checkout.path()),
            ssh.invocations().len(),
            ssh.every_invocation_is_bounded(),
            placed.path,
            placed.bin_dir,
        ),
        (
            remote_owner.clone(),
            Some(Some(remote_owner)),
            {
                let mut unowned = pointer.clone();
                unowned.owner = None;
                Some(unowned)
            },
            0o600,
            0o755,
            format!(
                "#!/bin/sh\nexec '{}' --session-file '{}' \"$@\"\n",
                real.display(),
                on_the_target.display()
            ),
            false,
            String::new(),
            6,
            true,
            on_the_target,
            Some(ssh.home().join(".tddy/sessions/s1/bin")),
        )
    );
}

#[tokio::test]
async fn a_target_without_tddy_tools_gets_the_pointer_but_no_wrapper() {
    // Given — an ssh session whose target has no `tddy-tools` on its login `PATH`
    let target_checkout = a_checkout();
    let ssh = a_stub_ssh();
    let pointer = the_pointer_in(target_checkout.path());
    let session_dir = tempfile::tempdir().unwrap();

    // When
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &ssh.host(),
    )
    .await
    .expect("the pointer is written on the target")
    .expect("an ssh pointer is the launch's to remove");

    // Then — the pointer is placed, the wrapper skipped, and the agent's `PATH` left alone
    let on_the_target = ssh.home().join(".tddy/sessions/s1/session.json");
    assert_eq!(
        (
            read_session_pointer_on(&tddy_fs_testing::DiskFs, &on_the_target).unwrap(),
            ssh.home().join(".tddy/sessions/s1/bin/tddy-tools").exists(),
            placed.bin_dir,
        ),
        (Some(pointer), false, None)
    );
}

#[tokio::test]
async fn the_owner_of_a_pointer_on_this_host_is_not_looked_up_over_ssh() {
    // Given — a pointer placed on this host
    let checkout = a_checkout();
    let session_dir = tempfile::tempdir().unwrap();
    let pointer = the_pointer_in(checkout.path());
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &PointerHost::Local,
    )
    .await
    .unwrap()
    .expect("a local pointer");

    // When
    let refused = record_remote_owner(&placed, &pointer, checkout.path(), "s1")
        .await
        .map_err(|status| status.code());

    // Then
    assert_eq!(refused, Err(tddy_rpc::Code::FailedPrecondition));
}

#[tokio::test]
async fn an_ssh_pointer_is_removed_when_the_agent_exits_and_when_the_session_is_deleted() {
    // Given — an ssh session's pointer, placed on the target
    let target_checkout = a_checkout();
    let ssh = a_stub_ssh();
    let session_dir = tempfile::tempdir().unwrap();
    let on_the_target = ssh.home().join(".tddy/sessions/s1/session.json");
    let pointer = the_pointer_in(target_checkout.path());
    let placed = place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &ssh.host(),
    )
    .await
    .expect("the pointer is written on the target");

    // When — its agent exits
    let on_exit = removing_session_pointer_on_exit(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        None,
        placed,
        false,
    )
    .expect("an ssh pointer is removed when its agent exits");
    on_exit(Arc::new(Mutex::new(
        tddy_task_terminal::TerminalCapture::new(),
    )))
    .await;
    let after_the_exit = on_the_target.exists();

    // ...and, placed again by a resume, its session is deleted
    place_session_pointer(
        &tddy_fs_testing::DiskFs,
        Some(&pointer),
        &a_session_placement(session_dir.path()),
        &ssh.host(),
    )
    .await
    .expect("the pointer is written again");
    let sessions = a_session_recording_an_ssh_worktree(target_checkout.path());
    crate::svc_signal_delete_session::remove_recorded_session_pointer_through(
        &tddy_fs_testing::DiskFs,
        &sessions.path().join("s1"),
        &ssh.dir.path().join("ssh"),
    )
    .await;
    let after_the_delete = on_the_target.exists();

    // Then — gone both times, through bounded ssh commands
    assert_eq!(
        (
            after_the_exit,
            after_the_delete,
            ssh.every_invocation_is_bounded()
        ),
        (false, false, true)
    );
}

// --- a session whose agent runs as another OS user than this daemon's (a supervised host) ---

const MANTAS_SESSION_HOME: &str = "/home/mantas/.tddy/sessions/s1";

/// `mantas`'s shell on this host, as the supervisor relays it: directory, permission and removal
/// commands succeed, and every call is recorded.
fn mantas_shell() -> tddy_remote_shell_testing::InMemoryShell {
    let shell = tddy_remote_shell_testing::InMemoryShell::new("os-user:mantas");
    shell.answers_when(|request| {
        let command = &request.command;
        (command.contains("mkdir") || command.contains("chmod") || command.contains("rm -f"))
            .then(|| tddy_remote_shell::ExecOutput::succeeded(""))
    });
    shell
}

fn as_mantas(shell: &tddy_remote_shell_testing::InMemoryShell) -> PointerHost {
    PointerHost::AsUser(crate::agent_session_home::UserSessionHome::new(
        Arc::new(shell.clone()) as Arc<dyn tddy_remote_shell::RemoteShell>,
        Path::new("/home/mantas"),
        "s1",
    ))
}

#[tokio::test]
async fn a_supervised_users_pointer_is_placed_owner_only_in_their_own_session_home() {
    // Given a session whose agent runs as mantas, and whose daemon record is in the daemon's data dir
    let shell = mantas_shell();
    let daemon_fs = tddy_fs_testing::MemFs::new();
    let worktree = Path::new("/mnt/data/Code/app/.worktrees/session-s1");
    let pointer = the_pointer_in(worktree);

    // When its pointer is placed
    let placed = place_session_pointer(
        &daemon_fs,
        Some(&pointer),
        &a_session_placement(Path::new(SESSION_DIR)),
        &as_mantas(&shell),
    )
    .await
    .map_err(|status| status.message)
    .expect("the pointer is placed")
    .expect("a managed session has a pointer");

    // Then mantas's shell wrote it, owner-only, in mantas's ~/.tddy/sessions/<id> — and the
    // daemon's session directory holds no pointer the agent could not read
    let pointer_path = format!("{MANTAS_SESSION_HOME}/session.json");
    let written: Option<SessionPointer> = shell
        .file(&pointer_path)
        .map(|bytes| serde_json::from_slice(&bytes).expect("the pointer is JSON"));
    assert_eq!(
        (
            placed.path.clone(),
            written,
            shell.file_mode(&pointer_path),
            tddy_fs_testing::Fs::exists(
                &daemon_fs,
                &Path::new(SESSION_DIR).join(SESSION_POINTER_FILENAME)
            ),
        ),
        (
            PathBuf::from(&pointer_path),
            Some(pointer),
            Some(tddy_remote_shell::FileMode::OwnerOnly),
            false,
        )
    );
}

#[tokio::test]
async fn a_supervised_users_wrapper_runs_the_daemons_tddy_tools_on_their_own_pointer() {
    // Given a session whose agent runs as mantas
    let shell = mantas_shell();
    let worktree = Path::new("/mnt/data/Code/app/.worktrees/session-s1");

    // When its pointer is placed
    let placed = place_session_pointer(
        &tddy_fs_testing::MemFs::new(),
        Some(&the_pointer_in(worktree)),
        &a_session_placement(Path::new(SESSION_DIR)),
        &as_mantas(&shell),
    )
    .await
    .map_err(|status| status.message)
    .expect("the pointer is placed")
    .expect("a managed session has a pointer");

    // Then the wrapper on the agent's PATH is in mantas's session home and execs the tddy-tools
    // this daemon resolved for the agent, on mantas's pointer — no login-PATH lookup decides it
    let wrapper_path = format!("{MANTAS_SESSION_HOME}/bin/tddy-tools");
    let wrapper = shell
        .file(&wrapper_path)
        .map(|bytes| String::from_utf8(bytes).expect("the wrapper is text"));
    assert_eq!(
        (
            placed.bin_dir.clone(),
            wrapper,
            shell
                .commands_run()
                .iter()
                .any(|command| command.contains("command -v tddy-tools")),
        ),
        (
            Some(PathBuf::from(format!("{MANTAS_SESSION_HOME}/bin"))),
            Some(tddy_core::session_pointer::render_session_tools_wrapper(
                REAL_TDDY_TOOLS,
                &format!("{MANTAS_SESSION_HOME}/session.json"),
            )),
            false,
        )
    );
}

#[tokio::test]
async fn a_supervised_users_pointer_is_removed_as_that_user_when_the_agent_exits() {
    // Given a pointer placed in mantas's own session home
    let shell = mantas_shell();
    let placed = PlacedSessionPointer {
        path: PathBuf::from(format!("{MANTAS_SESSION_HOME}/session.json")),
        bin_dir: Some(PathBuf::from(format!("{MANTAS_SESSION_HOME}/bin"))),
        host: as_mantas(&shell),
    };

    // When the agent exits and its pointer is removed
    remove_placed_pointer(&tddy_fs_testing::MemFs::new(), &placed).await;

    // Then mantas's shell removed exactly that file
    assert_eq!(
        shell.commands_run(),
        vec![format!("rm -f '{MANTAS_SESSION_HOME}/session.json'")]
    );
}
