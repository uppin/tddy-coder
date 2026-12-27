//! `tddy-tools git-ssh` as git runs it (`#key-unlock` 4/7): ask the session host, then run
//! `ssh -o BatchMode=yes` with git's arguments — or exit non-zero, and never run ssh.
//!
//! The session host is a real toolcall listener with a scripted `ssh-key` handler; `ssh` is a
//! stand-in on `PATH` that records its arguments.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_core::toolcall::{
    start_toolcall_listener_with_handlers, ListenerHandlers, SshKeyHandler, SshKeyRequest,
    SshKeyResponse,
};

/// The `tddy-tools` binary, absolute (a child given another working directory resolves a relative program path against it).
fn wrapper() -> String {
    tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_tddy-tools"))
}
/// The server whose key the session host has ready, and the one whose key it refuses.
const READY_HOST: &str = "ready.example.com";
const REFUSED_HOST: &str = "refused.example.com";
/// The server whose key the session host answers for only once the test lets it — an owner
/// still unlocking it.
const SLOW_HOST: &str = "slow.example.com";

/// Released by the test once it has read the wrapper's waiting line.
fn the_owner_has_answered() -> &'static tokio::sync::Notify {
    static ANSWERED: OnceLock<tokio::sync::Notify> = OnceLock::new();
    ANSWERED.get_or_init(tokio::sync::Notify::new)
}
const THE_REFUSAL: &str =
    "the key /home/ada/.ssh/id_ed25519 has a passphrase and no agent holds it";

/// What git passes its GIT_SSH_COMMAND for a fetch from `host` on port 2222.
fn git_passes(host: &str) -> Vec<String> {
    vec![
        "-p".to_string(),
        "2222".to_string(),
        format!("git@{host}"),
        "git-upload-pack '/acme/alpha.git'".to_string(),
    ]
}

/// A session host answering by the host the request names. One per test binary: the toolcall
/// listener's socket path is per process.
struct AHost;

#[async_trait]
impl SshKeyHandler for AHost {
    async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse {
        match request.host.as_str() {
            READY_HOST => SshKeyResponse::ready(),
            SLOW_HOST => {
                the_owner_has_answered().notified().await;
                SshKeyResponse::ready()
            }
            _ => SshKeyResponse::Refused {
                reason: THE_REFUSAL.to_string(),
            },
        }
    }
}

/// The session host's toolcall socket, started once for every test here.
fn the_session_host() -> &'static PathBuf {
    static HOST: OnceLock<(PathBuf, tempfile::TempDir)> = OnceLock::new();
    &HOST
        .get_or_init(|| {
            let data = tempfile::tempdir().unwrap();
            let (socket, requests) = start_toolcall_listener_with_handlers(
                std::sync::Arc::new(tddy_fs::DiskFs),
                None,
                None,
                data.path().to_path_buf(),
                ListenerHandlers {
                    ssh_key: Some(Arc::new(AHost)),
                    ..ListenerHandlers::default()
                },
            )
            .expect("a toolcall socket");
            std::mem::forget(requests);
            (socket, data)
        })
        .0
}

/// A `PATH` whose `ssh` writes its arguments, one per line, to `<dir>/ssh-args`.
struct AStandInSsh {
    dir: tempfile::TempDir,
}

fn a_stand_in_ssh() -> AStandInSsh {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let ssh = dir.path().join("ssh");
    std::fs::write(
        &ssh,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n",
            dir.path().join("ssh-args").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    AStandInSsh { dir }
}

impl AStandInSsh {
    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The arguments ssh ran with, or `None` when it never ran.
    fn ran_with(&self) -> Option<Vec<String>> {
        std::fs::read_to_string(self.dir.path().join("ssh-args"))
            .ok()
            .map(|text| text.lines().map(str::to_string).collect())
    }
}

/// Run the wrapper as git does for `host`, with `socket` as the session host (or none).
fn git_runs_the_wrapper(
    ssh: &AStandInSsh,
    host: &str,
    socket: Option<&PathBuf>,
) -> std::process::Output {
    let mut wrapper = Command::new(wrapper());
    wrapper
        .arg("git-ssh")
        .args(git_passes(host))
        .current_dir(std::env::temp_dir())
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", ssh.path().display()));
    if let Some(socket) = socket {
        wrapper.env("TDDY_SOCKET", socket);
    }
    wrapper.output().expect("the wrapper runs")
}

#[test]
fn once_the_host_answers_ready_ssh_runs_in_batch_mode_with_gits_arguments() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    // Given a session host whose key is ready
    let ssh = a_stand_in_ssh();

    // When git runs the wrapper
    let ran = git_runs_the_wrapper(&ssh, READY_HOST, Some(the_session_host()));

    // Then ssh ran in batch mode with exactly git's arguments after it
    assert!(ran.status.success(), "{ran:?}");
    let mut expected = vec!["-o".to_string(), "BatchMode=yes".to_string()];
    expected.extend(git_passes(READY_HOST));
    assert_eq!(ssh.ran_with(), Some(expected));
}

#[test]
fn a_refused_key_exits_non_zero_with_the_hosts_reason_and_ssh_never_runs() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    // Given a session host that cannot make the key usable
    let ssh = a_stand_in_ssh();

    // When git runs the wrapper
    let ran = git_runs_the_wrapper(&ssh, REFUSED_HOST, Some(the_session_host()));

    // Then git is told why, and ssh did not run
    assert!(!ran.status.success());
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(said.contains("/home/ada/.ssh/id_ed25519"), "{said}");
    assert_eq!(ssh.ran_with(), None);
}

#[test]
fn with_no_session_to_ask_the_wrapper_fails_without_running_ssh() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    // Given neither a toolcall socket nor the session's own-session credentials
    let ssh = a_stand_in_ssh();

    // When git runs the wrapper
    let ran = git_runs_the_wrapper(&ssh, READY_HOST, None);

    // Then it says there is no session its daemon can be reached for, and ssh did not run
    assert!(!ran.status.success());
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(
        said.contains("only inside a session the daemon launched"),
        "{said}"
    );
    assert_eq!(ssh.ran_with(), None);
}

#[test]
fn a_slow_answer_prints_one_waiting_line_and_a_fast_one_prints_none() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    use std::io::{BufRead as _, BufReader};
    use std::process::Stdio;

    // Given a session host whose owner is still unlocking the key
    let ssh = a_stand_in_ssh();
    let mut wrapper = Command::new(wrapper())
        .arg("git-ssh")
        .args(git_passes(SLOW_HOST))
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", ssh.path().display()))
        .env("TDDY_SOCKET", the_session_host())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the wrapper runs");

    // When git's ssh waits on it
    let mut stderr = BufReader::new(wrapper.stderr.take().expect("the wrapper's stderr"));
    let mut waiting = String::new();
    stderr.read_line(&mut waiting).expect("a line");

    // Then it says, once, that it waits for the owner, naming the host and the inbox
    assert!(
        waiting.contains("waiting") && waiting.contains(SLOW_HOST) && waiting.contains("inbox"),
        "{waiting}"
    );
    the_owner_has_answered().notify_one();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut stderr, &mut rest).expect("the rest of stderr");
    assert!(wrapper.wait().expect("the wrapper exits").success());
    assert!(!rest.contains("waiting"), "a second waiting line: {rest}");

    // And a key that is ready at once prints nothing
    let fast = git_runs_the_wrapper(&a_stand_in_ssh(), READY_HOST, Some(the_session_host()));
    assert_eq!(String::from_utf8_lossy(&fast.stderr), "");
}
