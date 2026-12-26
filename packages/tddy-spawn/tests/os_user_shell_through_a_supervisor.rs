//! A supervised daemon's commands for a session's user are run by the supervisor, as that user.
//!
//! On a supervised host the daemon is an unprivileged account of its own: it can neither become the
//! session's user nor, often, reach that user's home. Every process it starts for a user session —
//! a coding agent's one-shot (`agent create-chat`), git in the user's repository, a worktree write —
//! goes through `OsUserShell` over the supervisor backend, and the supervisor spawns it as the user.
//! This suite runs a real `tddy-supervisor` (in this process, over a real socket) and asks it.
//!
//! Linux only, and only as root: the supervisor drops to another account before exec, which needs
//! root, and `PR_SET_PDEATHSIG`, which only Linux has. Run it in a Linux container as root.

#![cfg(target_os = "linux")]

use std::ffi::CString;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_spawn::os_user_shell::OsUserShell;
use tddy_spawn::supervisor_client::SpawnBackendChoice;

/// The daemon's account: an unprivileged one of its own, as `tddy` is on a supervised host.
const THE_DAEMONS_ACCOUNT: &str = "daemon";

/// The session's user: an account other than the daemon's, which the supervisor spawns as. One
/// whose home (`/usr/games` on Debian) exists, since the supervisor starts the child there —
/// `nobody`'s is `/nonexistent`.
const THE_SESSIONS_USER: &str = "games";

/// What the user's stub agent prints for `create-chat`: Cursor's chat ids are UUIDs.
const THE_MINTED_CHAT: &str = "5d0c9a3e-7b1f-4e26-9a84-c3f2e1d0b7a6";

/// How long the in-process supervisor gets to bind its socket.
const SUPERVISOR_READY: Duration = Duration::from_secs(10);

fn is_root() -> bool {
    // SAFETY: reads this process's own effective uid.
    unsafe { libc::geteuid() == 0 }
}

/// `name`'s uid and gid, from the password database.
fn ids_of(name: &str) -> (u32, u32) {
    let name = CString::new(name).unwrap();
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut capacity = 1024_usize;
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    let errno = loop {
        let mut buffer = vec![0_u8; capacity];
        // SAFETY: `name` is a valid C string; `buffer` is owned by this call and outlives it, and
        // `entry` and `result` are read below before `buffer` is dropped.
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
        "the passwd lookup of the account failed (errno {errno})"
    );
    assert!(!result.is_null(), "the account exists");
    // SAFETY: `result` is non-null and points at `entry`, fully initialised above.
    unsafe { ((*result).pw_uid, (*result).pw_gid) }
}

fn write_executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A supervisor running in this process, managing one service of [`THE_DAEMONS_ACCOUNT`] — the
/// daemon, which is what authorizes that account to ask it for spawns — and allowed to spawn
/// [`THE_SESSIONS_USER`]'s `/bin/sh`. Its socket is the daemon group's (`0660`). Returns the socket.
fn a_supervisor_in(root: &Path) -> PathBuf {
    let socket = root.join("supervisor.sock");
    let cgroup = root.join("cgroup");
    std::fs::create_dir_all(&cgroup).unwrap();
    let service = root.join("daemon.sh");
    write_executable(&service, "#!/bin/sh\nexec sleep 3600\n");
    std::fs::write(
        root.join("users.yaml"),
        format!("- {{github_user: the-user, os_user: {THE_SESSIONS_USER}}}\n"),
    )
    .unwrap();
    let sh = std::fs::canonicalize("/bin/sh").unwrap();
    let config = root.join("supervisor.yaml");
    std::fs::write(
        &config,
        format!(
            "socket:\n  path: {socket}\n  group: {daemon}\n  mode: \"0660\"\n\
             shutdown_grace_secs: 1\n\
             services:\n  - name: daemon\n    exec_start: {service}\n    user: {daemon}\n\
             spawn_policy:\n  exec_roots: [{sh}]\n\
             cgroup:\n  base_override: {cgroup}\n  mount_root: {cgroup}\n  \
             controllers: [memory, cpu, pids]\n  supervisor_leaf: supervisor\n\
             users:\n  file: {users}\n  sockets_dir: {sockets}\n",
            socket = socket.display(),
            daemon = THE_DAEMONS_ACCOUNT,
            service = service.display(),
            sh = sh.display(),
            cgroup = cgroup.display(),
            users = root.join("users.yaml").display(),
            sockets = root.join("user-sockets").display(),
        ),
    )
    .unwrap();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        if let Err(error) = runtime.block_on(tddy_supervisor::run(&config)) {
            panic!("the supervisor stopped: {error:#}");
        }
    });
    let started = Instant::now();
    while std::os::unix::net::UnixStream::connect(&socket).is_err() {
        assert!(
            started.elapsed() < SUPERVISOR_READY,
            "the supervisor bound no socket at {} within {SUPERVISOR_READY:?}",
            socket.display()
        );
        std::thread::yield_now();
    }
    socket
}

/// The session's user's home, closed to everyone else (0700), holding a stub `agent` that mints
/// [`THE_MINTED_CHAT`]. Returns the agent.
fn the_users_agent_in_a_closed_home(root: &Path) -> PathBuf {
    let (uid, gid) = ids_of(THE_SESSIONS_USER);
    let home = root.join("home");
    let bin = home.join(".local/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let agent = bin.join("agent");
    write_executable(
        &agent,
        &format!("#!/bin/sh\n[ \"$1\" = create-chat ] && echo {THE_MINTED_CHAT}\n"),
    );
    for path in [&home, &home.join(".local"), &bin, &agent] {
        std::os::unix::fs::chown(path, Some(uid), Some(gid)).unwrap();
    }
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
    agent
}

/// Run `work` as [`THE_DAEMONS_ACCOUNT`]: on a thread of its own whose ids are that account's, with a
/// runtime on that thread alone, so every socket it dials carries the daemon's credentials. Linux
/// credentials are per thread; the raw `setres[ug]id` calls change this thread's, not the process's.
fn as_the_daemon<F, Fut, T>(work: F) -> T
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = T>,
    T: Send + 'static,
{
    let (uid, gid) = ids_of(THE_DAEMONS_ACCOUNT);
    std::thread::spawn(move || {
        // SAFETY: plain syscalls on this thread's own credentials; the group is changed first,
        // while the thread may still change it.
        unsafe {
            assert_eq!(libc::syscall(libc::SYS_setresgid, gid, gid, gid), 0);
            assert_eq!(libc::syscall(libc::SYS_setresuid, uid, uid, uid), 0);
        }
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(work())
    })
    .join()
    .unwrap()
}

#[test]
fn a_supervised_daemons_command_runs_as_the_sessions_user_and_reaches_their_closed_home() {
    if !is_root() {
        return;
    }
    // Given a supervisor, and the session's user's agent in a home closed to every other account
    let root = tempfile::tempdir().unwrap();
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let socket = a_supervisor_in(root.path());
    let agent = the_users_agent_in_a_closed_home(root.path());
    let command = format!("id -un && '{}' create-chat", agent.display());

    // When the daemon asks, through the user's shell, who runs the command and for a chat
    let ran = as_the_daemon(move || async move {
        OsUserShell::new(
            THE_SESSIONS_USER,
            SpawnBackendChoice::Supervisor {
                socket_path: socket,
            },
        )
        .exec(ExecRequest::new(command))
        .await
        .map(|output| {
            (
                output.status,
                String::from_utf8_lossy(&output.stdout).into_owned(),
            )
        })
        .map_err(|error| error.to_string())
    });

    // Then the supervisor ran it as the session's user, who could run their own agent
    assert_eq!(
        ran,
        Ok((0, format!("{THE_SESSIONS_USER}\n{THE_MINTED_CHAT}\n")))
    );
}
