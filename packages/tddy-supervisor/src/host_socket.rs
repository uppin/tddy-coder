//! Creating the per-OS-user host sockets a managed service declared.
//!
//! The daemon serves a socket per OS user for that user's tool sessions (`spawn_conversation`,
//! `github_token`). As an unprivileged child it cannot `chown` one to somebody else, so the root
//! supervisor makes each of them and hands the daemon the listener — the same way it hands over the
//! daemon's own socket, at the descriptors after it (see [`crate::socket`]).
//!
//! **Who can connect.** The socket is owned by the declared user, mode `0600`, in a directory owned
//! by that user, mode `0700`. Connecting needs search permission on the directory and write
//! permission on the socket, so only that user — and root — can. The daemon, an unprivileged
//! account of its own, is not among them; it does not need to be, because accepting on a listener it
//! was handed checks no file mode at all. On Linux the socket itself, not only its path, is given
//! to the user (`fchown` on the listener), so whoever holds the descriptor sees the user as its
//! owner: the daemon vets a handed socket by its descriptor when it may not stat the path.
//!
//! **No window.** The directory is taken back by the supervisor (root, `0700`) and the socket is
//! bound, restricted and given to the user — path and descriptor — *inside* it; the directory goes
//! to the user last. While the supervisor works, nothing the user (or anyone else) controls is in
//! the path, which is also what makes `chmod`/`chown` on the path safe: there is no symlink to be
//! swapped in for them to follow. For the same reason every directory *above* it must be writable
//! by nobody but root — somebody who could replace one could aim the supervisor's `chown` at any
//! file on the host.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixListener;
use std::path::Path;

use anyhow::Context;

use crate::config::HostSocket;
use crate::spawn_broker::accounts;

/// Mode of a host socket's directory, and of the socket inside it: the user, nobody else.
const DIRECTORY_MODE: u32 = 0o700;
const SOCKET_MODE: u32 = 0o600;

/// Create `socket`'s directory and socket for its user, bound and listening. See the module docs.
pub fn bind_host_socket_on(
    fs: &dyn tddy_fs_contract::Fs,
    service: &str,
    socket: &HostSocket,
) -> anyhow::Result<UnixListener> {
    let target = accounts::resolve_target_user(&socket.user).map_err(|error| {
        anyhow::anyhow!(
            "service `{service}`: host socket user `{}`: {error}",
            socket.user
        )
    })?;
    let directory = socket
        .path
        .parent()
        .context("a host socket path has a directory")?;
    let above = directory
        .parent()
        .context("a host socket directory has a parent")?;
    // SAFETY: read this process's own credentials.
    let (euid, egid) = unsafe { (libc::geteuid(), libc::getegid()) };

    fs.create_dir_all(above)
        .with_context(|| format!("create {}", above.display()))?;
    require_only_ours_can_write(fs, above, euid)?;
    // Created at exactly `DIRECTORY_MODE`: the port's mode-riding creation, where the
    // `DirBuilder` this replaces put the mode.
    let created = !fs.exists(directory);
    if created {
        fs.create_dir_all_with_mode(directory, DIRECTORY_MODE)
            .with_context(|| format!("create {}", directory.display()))?;
    }
    let result = prepare(
        fs,
        &socket.path,
        directory,
        (euid, egid),
        (target.uid, target.gid),
    );
    if result.is_err() && created {
        let _ = fs.remove_dir(directory);
    }
    let listener = result.with_context(|| {
        format!(
            "service `{service}`: host socket {} for `{}`",
            socket.path.display(),
            socket.user
        )
    })?;
    log::info!(
        target: "tddy_supervisor::host_socket",
        "created {} for `{}` (socket {SOCKET_MODE:o}, directory {DIRECTORY_MODE:o}) for service '{service}'",
        socket.path.display(),
        socket.user
    );
    Ok(listener)
}

/// Everything after the directory exists: reclaim it, bind inside it, give both to the user.
fn prepare(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    directory: &Path,
    (euid, egid): (u32, u32),
    (uid, gid): (u32, u32),
) -> anyhow::Result<UnixListener> {
    // By descriptor, not by path: `O_NOFOLLOW | O_DIRECTORY` refuses a link or a file standing in
    // for the directory, and every change below goes to the object that was checked. The port
    // has no descriptor operation, so the descriptor is opened and held directly, and its
    // owner is read by `fstat` on that same descriptor.
    let c_dir = std::ffi::CString::new(directory.as_os_str().as_encoded_bytes())
        .with_context(|| format!("{} is not a plain directory", directory.display()))?;
    let fd = unsafe {
        libc::open(
            c_dir.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd == -1 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context(format!("{} is not a plain directory", directory.display())));
    }
    let handle = unsafe { OwnedFd::from_raw_fd(fd) };
    let owner = {
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(handle.as_raw_fd(), &mut stat) } != 0 {
            return Err(anyhow::Error::new(std::io::Error::last_os_error())
                .context(format!("stat {}", directory.display())));
        }
        stat.st_uid
    };
    if owner != euid && owner != uid {
        anyhow::bail!(
            "{} is owned by uid {owner}, who is neither the supervisor nor the socket's user",
            directory.display()
        );
    }
    // Take it back first: while it is the user's they could be racing the steps below.
    change_owner(&handle, euid, egid)?;
    if unsafe { libc::fchmod(handle.as_raw_fd(), DIRECTORY_MODE as libc::mode_t) } != 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context("restrict the directory to its owner"));
    }

    clear_stale_socket(fs, path)?;
    let listener = UnixListener::bind(path).with_context(|| format!("bind {}", path.display()))?;
    let finish = || -> anyhow::Result<()> {
        fs.set_mode(path, SOCKET_MODE)
            .context("restrict the socket to its owner")?;
        lchown(path, uid, gid)?;
        #[cfg(target_os = "linux")]
        give_descriptor(&listener, uid, gid)?;
        // Last: the user gets the directory only once everything in it is theirs.
        change_owner(&handle, uid, gid)
    };
    if let Err(error) = finish() {
        let _ = fs.remove_file(path);
        return Err(error);
    }
    Ok(listener)
}

/// Refuse a directory — and any above it — that somebody other than this process's own account
/// could write to, unless it is sticky (the kernel's own `/tmp` rule).
fn require_only_ours_can_write(
    fs: &dyn tddy_fs_contract::Fs,
    directory: &Path,
    euid: u32,
) -> anyhow::Result<()> {
    let resolved = fs
        .canonicalize(directory)
        .with_context(|| format!("resolve {}", directory.display()))?;
    for ancestor in resolved.ancestors() {
        let meta = fs
            .metadata_follow(ancestor)
            .with_context(|| format!("stat {}", ancestor.display()))?;
        let sticky = meta.mode.unwrap_or(0) & 0o1000 != 0;
        if meta.uid != Some(0) && meta.uid != Some(euid) {
            anyhow::bail!(
                "{} is owned by uid {}, who could replace the path the supervisor chowns through",
                ancestor.display(),
                meta.uid.unwrap_or(u32::MAX)
            );
        }
        if meta.mode.unwrap_or(0) & 0o022 != 0 && !sticky {
            anyhow::bail!(
                "{} is writable by its group or by everyone (mode {:o}), so the path to the host \
                 socket could be redirected",
                ancestor.display(),
                meta.mode.unwrap_or(0) & 0o7777
            );
        }
    }
    Ok(())
}

/// Remove a file a previous run left at the socket's path — and only a socket.
fn clear_stale_socket(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> anyhow::Result<()> {
    // `metadata`, as before: the question stays about the name itself.
    match fs.metadata(path) {
        Ok(meta) if meta.kind == tddy_fs_contract::FsKind::Socket => fs
            .remove_file(path)
            .with_context(|| format!("remove the stale {}", path.display())),
        Ok(_) => anyhow::bail!(
            "{} exists and is not a socket; not removing it",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(anyhow::Error::new(error).context(format!("stat {}", path.display()))),
    }
}

fn change_owner(handle: &OwnedFd, uid: u32, gid: u32) -> anyhow::Result<()> {
    // SAFETY: `handle` is an open descriptor for the duration of the call.
    if unsafe { libc::fchown(handle.as_raw_fd(), uid, gid) } != 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context(format!("give the directory to uid {uid}")));
    }
    Ok(())
}

/// Give the listening socket itself — not only its path — to `uid`/`gid`.
///
/// On Linux `fstat` on a socket descriptor reports the socket's sockfs inode, which the kernel
/// stamps with the creator's fsuid (here root), and a `chown` of the path does not reach it. The
/// daemon the descriptor is handed to reads exactly that owner, because it may not traverse the
/// user's `0700` directory to stat the path, so without this it sees root's socket and refuses it.
/// Sockfs accepts `fchown`; macOS refuses it on a socket (`EINVAL`), and nothing there needs it.
#[cfg(target_os = "linux")]
fn give_descriptor(listener: &UnixListener, uid: u32, gid: u32) -> anyhow::Result<()> {
    // SAFETY: `listener` holds the descriptor open for the duration of the call.
    if unsafe { libc::fchown(listener.as_raw_fd(), uid, gid) } != 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context(format!("give the socket descriptor to uid {uid}")));
    }
    Ok(())
}

/// `chown` that never follows a link: what is changed is the entry at `path` itself.
fn lchown(path: &Path, uid: u32, gid: u32) -> anyhow::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .context("a host socket path has no nul byte")?;
    // SAFETY: `c_path` outlives the call.
    if unsafe { libc::lchown(c_path.as_ptr(), uid, gid) } != 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context(format!("give {} to uid {uid}", path.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _, PermissionsExt as _};
    use std::path::PathBuf;

    /// The account the tests run as — the one user whose ownership a non-root test can assert.
    fn this_user() -> String {
        tddy_testing_commons::os_user::this_os_user().name
    }

    fn a_workspace() -> tempfile::TempDir {
        tempfile::TempDir::new().expect("create a workspace")
    }

    /// `<workspace>/run/<user>/host.sock` for this account.
    fn a_host_socket(workspace: &Path) -> HostSocket {
        HostSocket {
            user: this_user(),
            path: workspace.join("run").join(this_user()).join("host.sock"),
        }
    }

    fn mode_of(path: &Path) -> u32 {
        std::fs::symlink_metadata(path)
            .expect("stat")
            .permissions()
            .mode()
            & 0o7777
    }

    #[test]
    fn creates_a_socket_owned_by_the_user_and_closed_to_everybody_else() {
        // Given
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());

        // When
        let _listener = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect("bind the host socket");

        // Then — owner, type and mode of both the socket and the directory it lives in
        let file = std::fs::symlink_metadata(&socket.path).expect("stat the socket");
        assert!(file.file_type().is_socket());
        assert_eq!(file.uid(), unsafe { libc::geteuid() });
        assert_eq!(mode_of(&socket.path), 0o600);
        let directory = socket.path.parent().unwrap();
        assert_eq!(std::fs::metadata(directory).unwrap().uid(), unsafe {
            libc::geteuid()
        });
        assert_eq!(mode_of(directory), 0o700);
    }

    #[test]
    fn hands_back_a_listener_that_accepts_connections() {
        // Given
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());
        let listener = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect("bind the host socket");

        // When the user connects
        let _client = std::os::unix::net::UnixStream::connect(&socket.path).expect("connect");

        // Then the listener the supervisor kept is the one that accepts it
        listener.accept().expect("accept the connection");
    }

    #[test]
    fn narrows_a_directory_that_was_left_wider() {
        // Given a directory from an earlier install that anybody can list
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());
        let directory = socket.path.parent().unwrap();
        std::fs::create_dir_all(directory).unwrap();
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o755)).unwrap();

        // When
        let _listener = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect("bind the host socket");

        // Then
        assert_eq!(mode_of(directory), 0o700);
    }

    #[test]
    fn replaces_a_socket_a_previous_run_left_behind() {
        // Given a dead supervisor's socket file
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());
        drop(
            bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
                .expect("first bind"),
        );
        assert!(socket.path.exists());

        // When
        let listener = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect("bind again");

        // Then it is a live listener again
        let _client = std::os::unix::net::UnixStream::connect(&socket.path).expect("connect");
        listener.accept().expect("accept the connection");
    }

    #[test]
    fn never_removes_a_file_that_is_not_a_socket() {
        // Given a regular file where the socket belongs
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());
        std::fs::create_dir_all(socket.path.parent().unwrap()).unwrap();
        std::fs::write(&socket.path, "precious").unwrap();

        // When
        let error = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect_err("refused");

        // Then
        assert!(format!("{error:#}").contains("not a socket"), "{error:#}");
        assert_eq!(std::fs::read_to_string(&socket.path).unwrap(), "precious");
    }

    #[test]
    fn refuses_an_account_the_host_does_not_have_and_creates_nothing() {
        // Given
        let workspace = a_workspace();
        let socket = HostSocket {
            user: "no-such-account-tddy".to_string(),
            path: workspace.path().join("run/ghost/host.sock"),
        };

        // When
        let error = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect_err("refused");

        // Then
        assert!(
            format!("{error:#}").contains("no-such-account-tddy"),
            "{error:#}"
        );
        assert!(!workspace.path().join("run").exists());
    }

    #[test]
    fn refuses_a_directory_that_is_a_symlink_and_leaves_its_target_alone() {
        // Given the user's directory replaced by a link to somewhere with a mode of its own
        let workspace = a_workspace();
        let socket = a_host_socket(workspace.path());
        let elsewhere = workspace.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        let directory = socket.path.parent().unwrap();
        std::fs::create_dir_all(directory.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, directory).unwrap();

        // When
        let error = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect_err("refused");

        // Then — nothing was chmod'ed or chown'ed through the link, and nothing was bound in it
        assert!(!format!("{error:#}").is_empty());
        assert_eq!(mode_of(&elsewhere), 0o755);
        assert!(std::fs::read_dir(&elsewhere).unwrap().next().is_none());
    }

    #[test]
    fn refuses_a_path_somebody_else_could_redirect() {
        // Given a directory above the socket's that anybody may write to and that is not sticky
        let workspace = a_workspace();
        let run: PathBuf = workspace.path().join("run");
        std::fs::create_dir(&run).unwrap();
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o777)).unwrap();
        let socket = a_host_socket(workspace.path());

        // When
        let error = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect_err("refused");

        // Then — it could have been swapped for a link aimed at any file the supervisor can chown
        assert!(format!("{error:#}").contains("writable"), "{error:#}");
        assert!(!socket.path.exists());
    }

    #[cfg(target_os = "linux")]
    fn is_root() -> bool {
        // SAFETY: reads this process's own credentials.
        unsafe { libc::geteuid() == 0 }
    }

    /// The owner the kernel reports for the socket behind `listener` — what an unprivileged
    /// daemon handed the descriptor reads, because it may not stat the path inside the user's
    /// `0700` directory.
    #[cfg(target_os = "linux")]
    fn owner_of_descriptor(listener: &UnixListener) -> u32 {
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: `stat` is a live buffer of the size `fstat` writes; the descriptor is open.
        let read = unsafe { libc::fstat(listener.as_raw_fd(), &mut stat) };
        assert_eq!(read, 0, "fstat the listener");
        stat.st_uid
    }

    /// On Linux a socket's descriptor names the uid that created it (`sock_alloc` stamps the
    /// sockfs inode with the creator's fsuid), and a `chown` of the path does not change it: the
    /// root supervisor's socket for `nobody` reported uid 0 through `fstat`, so the daemon it was
    /// handed to refused it as root's and every session start of that user failed.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a process that is root"]
    fn the_listeners_descriptor_belongs_to_the_socket_user_not_to_the_supervisor() {
        // Given the root supervisor, and a host socket for another account
        assert!(
            is_root(),
            "only root can create a socket for another account"
        );
        let workspace = a_workspace();
        let socket = HostSocket {
            user: "nobody".to_string(),
            path: workspace.path().join("run/nobody/daemon.sock"),
        };
        let nobody = accounts::resolve_target_user("nobody").expect("the host has `nobody`");

        // When
        let listener = bind_host_socket_on(&tddy_fs_testing::DiskFs, "tddy-daemon", &socket)
            .expect("bind the host socket");

        // Then the descriptor the daemon is handed reports the user, as the path does
        assert_eq!(owner_of_descriptor(&listener), nobody.uid);
        assert_eq!(
            std::fs::symlink_metadata(&socket.path)
                .expect("stat the socket")
                .uid(),
            nobody.uid
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn giving_the_descriptor_to_another_account_needs_the_privilege_to_chown() {
        // Given an unprivileged process's own listener
        if is_root() {
            return; // root may chown to anyone; the refusal this pins is the unprivileged one
        }
        let workspace = a_workspace();
        let listener =
            UnixListener::bind(workspace.path().join("daemon.sock")).expect("bind a listener");

        // When it tries to give the socket itself to root
        let refusal = give_descriptor(&listener, 0, 0).expect_err("the kernel refuses");

        // Then the kernel's refusal is reported, naming what was being changed
        assert!(
            format!("{refusal:#}").contains("socket descriptor"),
            "{refusal:#}"
        );
        assert_eq!(owner_of_descriptor(&listener), unsafe { libc::geteuid() });
    }
}
