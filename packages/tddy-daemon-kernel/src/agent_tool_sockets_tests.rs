//! Unit tests: the per-OS-user agent-tool socket (`#agent-tools` 26/28) — where it lives, who can
//! reach it, what it serves, which supervisor-handed descriptors are its, and that a user this
//! daemon cannot give one to is refused naming the setting.
//!
//! Every test binds a real unix socket under a temporary data dir as the account running it — the
//! one OS user a test can serve without privilege. Serving a *second* user (and that user being
//! unable to connect to the first one's socket) needs root and a real account: that is pinned by
//! the Linux-only privileged suites, not here.
//!
//! Changeset: docs/dev/changesets/2026-11-07-agent-tool-socket-per-os-user.md

// Test-only: included via `#[path]` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk binds below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use super::*;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::sync::Arc;
use std::time::Duration;

use crate::agent_tool_sockets::bind::user_socket_fds;
use crate::agent_tool_sockets::bind::InheritedAgentToolSocket;
use tddy_rpc::bridge::{RpcResult, RpcService};
use tddy_rpc::{RpcMessage, ServiceEntry, Status};

/// A session's connect gives up after this, rather than the test hanging on a socket nobody serves.
const A_CALL_ANSWERS_WITHIN: Duration = Duration::from_secs(10);

const A_ROSTER_SERVICE: &str = "test.Roster";
const ITS_ANSWER: &str = "answered by the daemon's roster";

fn this_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

fn is_root() -> bool {
    // SAFETY: reads this process's own credentials.
    unsafe { libc::geteuid() == 0 }
}

fn a_data_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("a temp data dir")
}

fn mode_of(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .expect("stat")
        .permissions()
        .mode()
        & 0o7777
}

/// A roster service that answers every call with [`ITS_ANSWER`].
struct ARosterService;

#[async_trait::async_trait]
impl RpcService for ARosterService {
    async fn handle_rpc(&self, _: &str, _: &str, _: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Ok(ITS_ANSWER.as_bytes().to_vec()))
    }
}

/// The client side of a connection hosts nothing.
struct NoService;

#[async_trait::async_trait]
impl RpcService for NoService {
    async fn handle_rpc(&self, _: &str, _: &str, _: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented("the client hosts nothing")))
    }
}

/// Per-OS-user sockets serving [`ARosterService`].
fn sockets_serving_a_roster() -> AgentToolSockets {
    let sockets = AgentToolSockets::new(
        AgentToolSocketPlacement::PerOsUser,
        tddy_stdio_testing::framing(),
    );
    sockets.install_roster(vec![ServiceEntry {
        name: A_ROSTER_SERVICE,
        service: Arc::new(ARosterService),
    }]);
    sockets
}

/// Call the roster over the socket at `path`, as a co-located agent does.
async fn a_call_over(path: &Path) -> Result<String, String> {
    let call = async {
        let stream = tokio::net::UnixStream::connect(path)
            .await
            .map_err(|e| format!("connect {}: {e}", path.display()))?;
        let (reader, writer) = tokio::io::split(stream);
        let tddy_stdio_contract::StdioConnection { client, run, .. } =
            tddy_stdio_testing::framing().open(
                Box::new(reader),
                Box::new(writer),
                Arc::new(NoService),
                tddy_rpc::RequestTransport::UnixSocket,
            );
        tokio::spawn(run);
        client
            .call_unary(A_ROSTER_SERVICE, "Anything", Vec::new())
            .await
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|status| status.message().to_string())
    };
    tokio::time::timeout(A_CALL_ANSWERS_WITHIN, call)
        .await
        .unwrap_or_else(|_| Err("the call was not answered in time".to_string()))
}

/// A listener shaped as the supervisor makes one — `<root>/<user>/daemon.sock`, directory `0700`,
/// socket `0600`, both this account's — outside any data dir.
fn a_supervisor_made_socket(root: &Path, user: &str) -> InheritedAgentToolSocket {
    use std::os::unix::fs::DirBuilderExt;
    let directory = root.join(user);
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&directory)
        .expect("the user's directory is created");
    let path = directory.join(USER_SOCKET_FILE);
    let listener = UnixListener::bind(&path).expect("the socket binds");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("the socket is restricted");
    InheritedAgentToolSocket {
        os_user: user.to_string(),
        listener,
        path,
    }
}

#[tokio::test]
async fn a_users_socket_is_owner_only_inside_an_owner_only_directory_of_its_own() {
    // Given a server daemon's sockets
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let user = this_os_user();

    // When a session of this user asks for its socket
    let path = sockets
        .ensure_bound(&user, data.path())
        .await
        .map_err(|e| format!("{e:#}"));

    // Then it is `<data>/run/<user>/daemon.sock`: a 0600 socket in a 0700 directory,
    // both the user's
    let expected = data.path().join("run").join(&user).join(USER_SOCKET_FILE);
    let shape = path.as_ref().ok().map(|path| {
        let socket = std::fs::symlink_metadata(path).expect("stat the socket");
        let directory = path.parent().expect("a directory");
        (
            socket.file_type().is_socket(),
            mode_of(path),
            mode_of(directory),
            socket.uid(),
            std::fs::metadata(directory).expect("stat").uid(),
        )
    });
    // SAFETY: reads this process's own credentials.
    let me = unsafe { libc::geteuid() };
    assert_eq!(
        (path.clone(), shape),
        (Ok(expected), Some((true, 0o600, 0o700, me, me)))
    );
}

#[tokio::test]
async fn a_call_over_a_users_socket_reaches_the_daemons_roster() {
    // Given a user's socket, bound
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let path = sockets
        .ensure_bound(&this_os_user(), data.path())
        .await
        .map_err(|e| format!("{e:#}"));

    // When a co-located agent calls over it
    let answered = match &path {
        Ok(path) => a_call_over(path).await,
        Err(refused) => Err(refused.clone()),
    };

    // Then the roster answered
    assert_eq!(answered, Ok(ITS_ANSWER.to_string()));
}

#[tokio::test]
async fn a_daemon_that_stops_serving_leaves_no_socket_and_binds_afresh_when_asked_again() {
    // Given a user's socket this daemon bound and serves
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let user = this_os_user();
    let path = sockets
        .ensure_bound(&user, data.path())
        .await
        .expect("the socket is bound");

    // When the daemon stops serving
    sockets.stop_serving();

    // Then the file it bound is gone, so no session is pointed at a dead peer
    assert!(!path.exists(), "{} is left behind", path.display());

    // And a later session of that user is served again, on the same path
    let again = sockets
        .ensure_bound(&user, data.path())
        .await
        .expect("the socket is bound again");
    assert_eq!(again, path);
    assert_eq!(a_call_over(&again).await, Ok(ITS_ANSWER.to_string()));
}

#[tokio::test]
async fn stopping_leaves_a_socket_the_supervisor_made_where_it_is() {
    // Given a socket the supervisor made for this user, served by the daemon
    let root = tempfile::tempdir().expect("a temp root");
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let user = this_os_user();
    sockets.adopt_inherited(vec![a_supervisor_made_socket(root.path(), &user)]);
    let path = sockets
        .ensure_bound(&user, data.path())
        .await
        .expect("the inherited socket is served");

    // When the daemon stops serving
    sockets.stop_serving();

    // Then the file is still there: it is the supervisor's to remove, not this daemon's
    assert!(path.exists(), "{} was removed", path.display());
}

#[tokio::test]
async fn two_sessions_of_one_user_share_one_socket() {
    // Given one user's socket, bound by a first session
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let user = this_os_user();
    let first = sockets
        .ensure_bound(&user, data.path())
        .await
        .map_err(|e| format!("{e:#}"));

    // When a second session of the same user asks
    let second = sockets
        .ensure_bound(&user, data.path())
        .await
        .map_err(|e| format!("{e:#}"));

    // Then both are told the same, served path
    assert!(first.is_ok(), "{first:?}");
    assert_eq!(second, first);
}

#[tokio::test]
async fn an_unlisted_user_under_the_supervisor_is_refused_naming_the_setting() {
    // Given a daemon without the privilege to chown — as under tddy-supervisor — and another
    // account's name
    if is_root() {
        return; // root can chown anywhere; the refusal this pins is the unprivileged one
    }
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let another_account = "root";

    // When a session of that account asks for its socket
    let refusal = sockets
        .ensure_bound(another_account, data.path())
        .await
        .map(|path| path.display().to_string())
        .map_err(|e| format!("{e:#}"));

    // Then it is refused, naming the file to map the user in, and nothing is left behind
    let names_the_setting = refusal.as_ref().err().map(|why| why.contains("users.yaml"));
    assert_eq!(
        (
            names_the_setting,
            data.path().join("run").join(another_account).exists()
        ),
        (Some(true), false),
        "{refusal:?}"
    );
}

#[tokio::test]
async fn an_inherited_socket_is_served_at_its_own_path_instead_of_binding_one() {
    // Given a daemon handed this user's socket by the supervisor
    let root = tempfile::tempdir().expect("a temp root");
    let data = a_data_dir();
    let user = this_os_user();
    let sockets = sockets_serving_a_roster();
    let inherited = a_supervisor_made_socket(root.path(), &user);
    let its_path = inherited.path.clone();
    sockets.adopt_inherited(vec![inherited]);

    // When a session of that user asks for its socket, and calls over it
    let path = sockets
        .ensure_bound(&user, data.path())
        .await
        .map_err(|e| format!("{e:#}"));
    let answered = match &path {
        Ok(path) => a_call_over(path).await,
        Err(refused) => Err(refused.clone()),
    };

    // Then it is the supervisor's socket, serving the roster — nothing was bound under the data dir
    assert_eq!(
        (path, answered, data.path().join("run").exists()),
        (Ok(its_path), Ok(ITS_ANSWER.to_string()), false)
    );
}

#[test]
fn a_user_name_that_could_escape_the_directory_names_no_socket() {
    // Given
    let data = a_data_dir();

    // When
    let path = user_socket_path_for_user(data.path(), "../elsewhere");

    // Then
    assert!(path.is_err(), "{path:?}");
}

#[test]
fn a_data_dir_too_deep_for_a_unix_socket_names_no_socket() {
    // Given a data dir deeper than AF_UNIX allows
    let deep = a_data_dir().path().join("a".repeat(120));

    // When
    let path = user_socket_path_for_user(&deep, &this_os_user());

    // Then
    assert!(path.is_err(), "{path:?}");
}

// ---------------------------------------------------------------------------------------------
// An embedded host's socket: one per instance, never another instance's
// ---------------------------------------------------------------------------------------------

/// One Tddy Desktop instance's sockets, serving [`ARosterService`].
fn an_embedded_host_serving_a_roster() -> AgentToolSockets {
    let sockets = AgentToolSockets::new(
        AgentToolSocketPlacement::Embedded,
        tddy_stdio_testing::framing(),
    );
    sockets.install_roster(vec![ServiceEntry {
        name: A_ROSTER_SERVICE,
        service: Arc::new(ARosterService),
    }]);
    sockets
}

#[tokio::test]
async fn an_embedded_host_serves_its_roster_on_the_socket_it_tells_a_session() {
    // Given an embedded host
    let data = a_data_dir();
    let host = an_embedded_host_serving_a_roster();

    // When a session asks for its socket, and its agent calls over it
    let path = host
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound");

    // Then the roster answered
    assert_eq!(a_call_over(&path).await, Ok(ITS_ANSWER.to_string()));
}

#[tokio::test]
async fn two_embedded_hosts_on_one_data_dir_each_serve_their_own_socket() {
    // Given two instances of the application on one data dir
    let data = a_data_dir();
    let first = an_embedded_host_serving_a_roster();
    let second = an_embedded_host_serving_a_roster();

    // When each tells a session its socket
    let first_path = first
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the first instance's socket is bound");
    let second_path = second
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the second instance's socket is bound");

    // Then they are two sockets, and each instance answers on its own
    assert_ne!(first_path, second_path);
    assert_eq!(
        (
            a_call_over(&first_path).await,
            a_call_over(&second_path).await
        ),
        (Ok(ITS_ANSWER.to_string()), Ok(ITS_ANSWER.to_string()))
    );
}

#[tokio::test]
async fn an_embedded_host_that_exits_leaves_another_instances_sessions_served() {
    // Given an instance serving its sessions, and a second instance started on the same data dir
    let data = a_data_dir();
    let first = an_embedded_host_serving_a_roster();
    let first_path = first
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the first instance's socket is bound");
    let second = an_embedded_host_serving_a_roster();
    second
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the second instance's socket is bound");

    // When the second instance exits
    second.stop_serving();
    drop(second);

    // Then the first instance still tells its sessions its own socket, and answers on it
    let told = first
        .ensure_bound(&this_os_user(), data.path())
        .await
        .map_err(|e| format!("{e:#}"));
    assert_eq!(told, Ok(first_path.clone()));
    assert_eq!(a_call_over(&first_path).await, Ok(ITS_ANSWER.to_string()));
}

#[tokio::test]
async fn an_embedded_host_that_stops_serving_leaves_no_socket_behind() {
    // Given an embedded host serving its socket
    let data = a_data_dir();
    let host = an_embedded_host_serving_a_roster();
    let path = host
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound");

    // When it stops serving
    host.stop_serving();

    // Then its file is gone, so nothing is pointed at a dead peer
    assert!(!path.exists(), "{} is left behind", path.display());
}

#[tokio::test]
async fn an_embedded_host_whose_socket_file_was_removed_serves_its_sessions_on_a_new_one() {
    // Given an embedded host whose socket file was removed under it — macOS clears `$TMPDIR`
    let data = a_data_dir();
    let host = an_embedded_host_serving_a_roster();
    let removed = host
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound");
    std::fs::remove_file(&removed).expect("the socket file is removed");

    // When the next session asks for its socket
    let path = host
        .ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound again");

    // Then it is served there
    assert_eq!(a_call_over(&path).await, Ok(ITS_ANSWER.to_string()));
}

/// The pid of a process that has exited, and so names no live instance.
fn a_pid_that_has_exited() -> u32 {
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("`true` runs");
    let pid = child.id();
    child.wait().expect("`true` exits");
    pid
}

#[tokio::test]
async fn an_embedded_host_clears_the_socket_an_instance_that_is_gone_left_behind() {
    // Given the socket file of an instance killed before it could remove it: binding creates the
    // file, and dropping the listener does not unlink it
    let left_behind = crate::agent_tool_socket::instance_socket_path(a_pid_that_has_exited(), 0);
    let _ = std::fs::remove_file(&left_behind);
    drop(UnixListener::bind(&left_behind).expect("the dead instance's socket binds"));
    let data = a_data_dir();
    let host = an_embedded_host_serving_a_roster();

    // When an embedded host binds its own
    host.ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound");

    // Then the dead instance's file is gone
    assert!(
        !left_behind.exists(),
        "{} is left behind",
        left_behind.display()
    );
}

#[tokio::test]
async fn an_embedded_host_leaves_the_socket_of_a_live_process_where_it_is() {
    // Given a socket file named for a process that is running — pid 1 always is, and is not this
    // account's, which is the case `kill(pid, 0)` answers `EPERM` for
    let live = crate::agent_tool_socket::instance_socket_path(1, 0);
    let _ = std::fs::remove_file(&live);
    drop(UnixListener::bind(&live).expect("the live instance's socket binds"));
    let data = a_data_dir();
    let host = an_embedded_host_serving_a_roster();

    // When an embedded host binds its own
    host.ensure_bound(&this_os_user(), data.path())
        .await
        .expect("the embedded socket is bound");
    let still_there = live.exists();
    let _ = std::fs::remove_file(&live);

    // Then that file is left where it is
    assert!(still_there, "{} was removed", live.display());
}

// ---------------------------------------------------------------------------------------------
// One daemon socket per mapped OS user (`#agent-tools` 31/32)
// ---------------------------------------------------------------------------------------------

#[test]
fn an_unsupervised_daemon_derives_one_socket_per_user_under_its_run_dir() {
    // Given
    let data = a_data_dir();

    // When
    let path = user_socket_path_for_user(data.path(), "alice").expect("alice can have a socket");

    // Then one generic socket, replacing both run/<user>/host.sock and run-agent-tools/<user>/
    assert_eq!(
        path,
        data.path().join("run").join("alice").join(USER_SOCKET_FILE)
    );
}

#[test]
fn reads_each_user_socket_among_the_handed_over_ones() {
    // Given the service's own socket at 3, then alice's and bob's one socket each
    let names = "connection:user.alice:user.bob";

    // When
    let descriptors = user_socket_fds(7, Some("7"), Some("3"), Some(names));

    // Then
    assert_eq!(
        descriptors,
        vec![("alice".to_string(), 4), ("bob".to_string(), 5)]
    );
}

#[tokio::test]
async fn a_supervised_daemon_derives_no_socket_path_of_its_own() {
    // Given a supervised daemon handed no socket for this account — which it could bind for itself
    let data = a_data_dir();
    let sockets = AgentToolSockets::new(
        AgentToolSocketPlacement::Supervised,
        tddy_stdio_testing::framing(),
    );
    sockets.install_roster(Vec::new());

    // When a session of this account asks for its socket
    let refusal = sockets
        .ensure_bound(&this_os_user(), data.path())
        .await
        .map(|path| path.display().to_string())
        .map_err(|e| format!("{e:#}"));

    // Then it is refused, naming the file the user must be mapped in, and nothing is bound
    let names_users_yaml = refusal.as_ref().err().map(|why| why.contains("users.yaml"));
    assert_eq!(
        (
            names_users_yaml,
            data.path().join("run").exists(),
            data.path().join("run").exists()
        ),
        (Some(true), false, false),
        "{refusal:?}"
    );
}

/// A filesystem on which nothing under `dir` can be statted — the unprivileged supervised daemon
/// facing a user's `0700` socket directory — delegating everything else to the disk.
#[derive(Debug)]
struct UnstattableUnder {
    dir: PathBuf,
}

impl UnstattableUnder {
    fn refuses(&self, path: &Path) -> std::io::Result<()> {
        if path.starts_with(&self.dir) {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        }
        Ok(())
    }
}

impl tddy_fs::Fs for UnstattableUnder {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        tddy_fs::DiskFs.read(path)
    }
    fn read_to_string(&self, path: &Path) -> std::io::Result<String> {
        tddy_fs::DiskFs.read_to_string(path)
    }
    fn write(&self, path: &Path, contents: &[u8]) -> std::io::Result<()> {
        tddy_fs::DiskFs.write(path, contents)
    }
    fn create_new(&self, path: &Path, contents: &[u8]) -> std::io::Result<()> {
        tddy_fs::DiskFs.create_new(path, contents)
    }
    fn create_new_with_mode(&self, path: &Path, contents: &[u8], mode: u32) -> std::io::Result<()> {
        tddy_fs::DiskFs.create_new_with_mode(path, contents, mode)
    }
    fn append(&self, path: &Path, contents: &[u8]) -> std::io::Result<()> {
        tddy_fs::DiskFs.append(path, contents)
    }
    fn write_atomic(&self, path: &Path, contents: &[u8], mode: Option<u32>) -> std::io::Result<()> {
        tddy_fs::DiskFs.write_atomic(path, contents, mode)
    }
    fn create_dir_all_with_mode(&self, path: &Path, mode: u32) -> std::io::Result<()> {
        tddy_fs::DiskFs.create_dir_all_with_mode(path, mode)
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.create_dir_all(path)
    }
    fn hard_link(&self, original: &Path, link: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.hard_link(original, link)
    }
    fn copy(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.copy(from, to)
    }
    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.remove_dir(path)
    }
    fn remove_dir_all(&self, path: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.remove_dir_all(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        tddy_fs::DiskFs.rename(from, to)
    }
    fn metadata_follow(&self, path: &Path) -> std::io::Result<tddy_fs::FsMetadata> {
        self.refuses(path)?;
        tddy_fs::DiskFs.metadata_follow(path)
    }
    fn metadata(&self, path: &Path) -> std::io::Result<tddy_fs::FsMetadata> {
        self.refuses(path)?;
        tddy_fs::DiskFs.metadata(path)
    }
    fn read_dir(&self, path: &Path) -> std::io::Result<Vec<PathBuf>> {
        self.refuses(path)?;
        tddy_fs::DiskFs.read_dir(path)
    }
    fn set_mode(&self, path: &Path, mode: u32) -> std::io::Result<()> {
        tddy_fs::DiskFs.set_mode(path, mode)
    }
    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.refuses(path)?;
        tddy_fs::DiskFs.canonicalize(path)
    }
}

/// A supervised daemon handed this user's socket, and a filesystem on which the daemon may not
/// stat anything inside that socket's directory.
fn a_supervised_daemon_blind_to_its_handed_socket(
    root: &Path,
) -> (AgentToolSockets, UnstattableUnder, PathBuf) {
    let sockets = AgentToolSockets::new(
        AgentToolSocketPlacement::Supervised,
        tddy_stdio_testing::framing(),
    );
    sockets.install_roster(vec![ServiceEntry {
        name: A_ROSTER_SERVICE,
        service: Arc::new(ARosterService),
    }]);
    let inherited = a_supervisor_made_socket(root, &this_os_user());
    let its_path = inherited.path.clone();
    let blind = UnstattableUnder {
        dir: its_path
            .parent()
            .expect("the socket has a directory")
            .to_path_buf(),
    };
    sockets.adopt_inherited(vec![inherited]);
    (sockets, blind, its_path)
}

#[tokio::test]
async fn a_handed_over_socket_is_served_though_the_daemon_may_not_stat_its_path() {
    // Given a supervised daemon handed this user's socket, inside a directory it may not search
    let root = tempfile::tempdir().expect("a temp root");
    let data = a_data_dir();
    let (sockets, blind, its_path) = a_supervised_daemon_blind_to_its_handed_socket(root.path());

    // When the user's first session asks for its socket, and calls over it
    let path = sockets
        .ensure_bound_on(&blind, &this_os_user(), data.path())
        .await
        .map_err(|e| format!("{e:#}"));
    let answered = match &path {
        Ok(path) => a_call_over(path).await,
        Err(refused) => Err(refused.clone()),
    };

    // Then it is told the handed socket's path, and the roster answers there
    assert_eq!((path, answered), (Ok(its_path), Ok(ITS_ANSWER.to_string())));
}

#[tokio::test]
async fn a_second_session_is_served_the_handed_over_socket_the_daemon_may_not_stat() {
    // Given a supervised daemon already serving this user's handed socket, inside a directory it
    // may not search
    let root = tempfile::tempdir().expect("a temp root");
    let data = a_data_dir();
    let (sockets, blind, its_path) = a_supervised_daemon_blind_to_its_handed_socket(root.path());
    let first = sockets
        .ensure_bound_on(&blind, &this_os_user(), data.path())
        .await
        .map_err(|e| format!("{e:#}"));

    // When a second session of the same user asks
    let second = sockets
        .ensure_bound_on(&blind, &this_os_user(), data.path())
        .await
        .map_err(|e| format!("{e:#}"));
    let answered = match &second {
        Ok(path) => a_call_over(path).await,
        Err(refused) => Err(refused.clone()),
    };

    // Then both are told the handed socket's path, and it still answers
    assert_eq!(
        (first, second, answered),
        (
            Ok(its_path.clone()),
            Ok(its_path),
            Ok(ITS_ANSWER.to_string())
        )
    );
}

#[tokio::test]
async fn a_users_socket_whose_file_was_removed_is_bound_afresh_for_the_next_session() {
    // Given a user's socket this daemon bound, whose file was then removed under it
    let data = a_data_dir();
    let sockets = sockets_serving_a_roster();
    let user = this_os_user();
    let removed = sockets
        .ensure_bound(&user, data.path())
        .await
        .expect("the socket is bound");
    std::fs::remove_file(&removed).expect("the socket file is removed");

    // When the next session of that user asks
    let path = sockets
        .ensure_bound(&user, data.path())
        .await
        .map_err(|e| format!("{e:#}"));
    let answered = match &path {
        Ok(path) => a_call_over(path).await,
        Err(refused) => Err(refused.clone()),
    };

    // Then the socket is bound afresh at the same path, and answers there
    assert_eq!((path, answered), (Ok(removed), Ok(ITS_ANSWER.to_string())));
}

/// Root-only, Linux: the supervised daemon on a real host — an unprivileged account that cannot
/// search the `0700` directory the supervisor made the user's socket in.
#[cfg(target_os = "linux")]
mod a_daemon_that_cannot_search_the_users_directory {
    use super::*;

    /// The user the supervisor made the socket for.
    const THE_SOCKETS_USER: &str = "nobody";
    /// The account the daemon runs as — present in every Debian image, and not the socket's user.
    const THE_DAEMONS_ACCOUNT: &str = "daemon";

    fn ids_of(account: &str) -> (u32, u32) {
        let name = std::ffi::CString::new(account).expect("an account name");
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut capacity = 1024_usize;
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let errno = loop {
            let mut buffer = vec![0_u8; capacity];
            // SAFETY: `name` is a valid C string; `buffer` is owned by this call and outlives it,
            // and `entry` and `result` are read below before `buffer` is dropped.
            let errno = unsafe {
                libc::getpwnam_r(
                    name.as_ptr(),
                    &mut entry,
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                    &mut result,
                )
            };
            if errno == libc::ERANGE {
                capacity *= 2;
                continue;
            }
            break errno;
        };
        assert!(
            errno == 0,
            "the passwd lookup of {account} failed (errno {errno})"
        );
        assert!(!result.is_null(), "{account} has a passwd entry");
        // SAFETY: `result` is non-null and points at `entry`, fully initialised above.
        unsafe { ((*result).pw_uid, (*result).pw_gid) }
    }

    /// `<root>/nobody/daemon.sock` as `tddy-supervisor` leaves it: directory `0700` and socket
    /// `0600`, path, directory and descriptor all the user's.
    fn the_supervisor_made_socket(root: &Path) -> InheritedAgentToolSocket {
        use std::os::fd::AsRawFd;
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o755))
            .expect("the root is searchable");
        let socket = a_supervisor_made_socket(root, THE_SOCKETS_USER);
        let (uid, gid) = ids_of(THE_SOCKETS_USER);
        std::os::unix::fs::lchown(&socket.path, Some(uid), Some(gid))
            .expect("the socket path is the user's");
        std::os::unix::fs::chown(socket.path.parent().unwrap(), Some(uid), Some(gid))
            .expect("the directory is the user's");
        // SAFETY: the listener holds the descriptor open for the call.
        let given = unsafe { libc::fchown(socket.listener.as_raw_fd(), uid, gid) };
        assert_eq!(given, 0, "the descriptor is the user's");
        socket
    }

    /// Run `act` on this thread with the daemon account's filesystem identity — which drops the
    /// capabilities that let root search any directory — then take root's back.
    fn as_the_daemons_account<T>(act: impl FnOnce() -> T) -> T {
        let (uid, gid) = ids_of(THE_DAEMONS_ACCOUNT);
        // SAFETY: per-thread filesystem ids of this test's own thread, restored below.
        unsafe {
            libc::setfsgid(gid);
            libc::setfsuid(uid);
            // An invalid id changes nothing and answers the current one.
            assert_eq!(
                libc::setfsuid(u32::MAX) as u32,
                uid,
                "the identity was dropped"
            );
        }
        let acted = act();
        // SAFETY: as above.
        unsafe {
            libc::setfsuid(0);
            libc::setfsgid(0);
        }
        acted
    }

    fn a_supervised_daemon_handed(socket: InheritedAgentToolSocket) -> AgentToolSockets {
        let sockets = AgentToolSockets::new(
            AgentToolSocketPlacement::Supervised,
            tddy_stdio_testing::framing(),
        );
        sockets.install_roster(vec![ServiceEntry {
            name: A_ROSTER_SERVICE,
            service: Arc::new(ARosterService),
        }]);
        sockets.adopt_inherited(vec![socket]);
        sockets
    }

    #[tokio::test]
    async fn is_served_the_users_handed_socket_on_the_first_session() {
        if !is_root() {
            return; // making another account's socket, and taking its identity, need root
        }
        // Given a supervised daemon handed nobody's socket, and the daemon's account unable to
        // search nobody's directory
        let root = tempfile::tempdir().expect("a temp root");
        let data = a_data_dir();
        let socket = the_supervisor_made_socket(root.path());
        let its_path = socket.path.clone();
        let sockets = a_supervised_daemon_handed(socket);

        // When nobody's first session asks for its socket, as the daemon's account
        let (cannot_stat, path) = as_the_daemons_account(|| {
            (
                std::fs::symlink_metadata(&its_path)
                    .map_err(|e| e.kind())
                    .err(),
                sockets
                    .ensure_bound_blocking(THE_SOCKETS_USER, data.path())
                    .map_err(|e| format!("{e:#}")),
            )
        });
        let answered = match &path {
            Ok(path) => a_call_over(path).await,
            Err(refused) => Err(refused.clone()),
        };

        // Then — though the daemon could not stat the path — it is told the handed socket's path,
        // and the roster answers there
        assert_eq!(
            (cannot_stat, path, answered),
            (
                Some(std::io::ErrorKind::PermissionDenied),
                Ok(its_path),
                Ok(ITS_ANSWER.to_string())
            )
        );
    }

    #[tokio::test]
    async fn is_served_the_users_handed_socket_on_a_second_session() {
        if !is_root() {
            return; // making another account's socket, and taking its identity, need root
        }
        // Given a supervised daemon serving nobody's handed socket, its account unable to search
        // nobody's directory
        let root = tempfile::tempdir().expect("a temp root");
        let data = a_data_dir();
        let socket = the_supervisor_made_socket(root.path());
        let its_path = socket.path.clone();
        let sockets = a_supervised_daemon_handed(socket);
        let first = as_the_daemons_account(|| {
            sockets
                .ensure_bound_blocking(THE_SOCKETS_USER, data.path())
                .map_err(|e| format!("{e:#}"))
        });

        // When a second session of nobody's asks, as the daemon's account
        let second = as_the_daemons_account(|| {
            sockets
                .ensure_bound_blocking(THE_SOCKETS_USER, data.path())
                .map_err(|e| format!("{e:#}"))
        });

        // Then both are told the handed socket's path
        assert_eq!((first, second), (Ok(its_path.clone()), Ok(its_path)));
    }
}
