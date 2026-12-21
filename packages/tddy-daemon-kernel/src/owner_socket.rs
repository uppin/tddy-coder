//! Sockets bound for one OS user and owner-only, and the ones `tddy-supervisor` binds for it and
//! hands over — the machinery the per-OS-user **host-session** socket and the per-OS-user
//! **agent-tool** socket share.
//!
//! **Binding** ([`bind_owner_only`]). The directory is `0o700` and the socket `0o600`, both owned
//! by the OS user the sessions run as — a `chown` this process is not privileged to make **refuses
//! the bind** rather than widening anything. There is never a window with wider permissions: the
//! directory is narrowed to `0o700` *before* the socket is created inside it, so whatever mode the
//! socket is born with, nobody else can reach it; ownership moves last, directory after socket. A
//! stale file a dead daemon left is replaced only after checking it is a socket, ours (or the target
//! user's), and that nothing listens on it; a socket something *is* listening on is never taken over.
//!
//! **Adopting** ([`adopt_descriptor`]). Under `tddy-supervisor` the daemon is an unprivileged child
//! and cannot make that `chown`, so the root supervisor creates the socket and passes the listener
//! down, announced in `LISTEN_FDNAMES` as `<prefix><os user>` ([`descriptors_named`]). Only what
//! checks out here is adopted, whatever the variables claim: an open, listening unix socket bound to
//! a path, whose file is a socket owned by the very user it is named for and closed to group and
//! others. Anything else is closed and its user left to the refusal [`OwnerSocketKind`] names.
//!
//! **Who can connect.** Only that user, and root. A file's mode is checked when somebody `connect`s
//! to the path, never when the holder of a listener `accept`s on it, so the daemon is neither and
//! does not need to be.

use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};

/// Which kind of per-OS-user socket is being bound or adopted: how a refusal names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerSocketKind {
    /// The socket, as a refusal names it.
    pub noun: &'static str,
}

impl OwnerSocketKind {
    /// The host-session socket.
    pub const HOST_SESSION: OwnerSocketKind = OwnerSocketKind {
        noun: "host-session socket",
    };
    /// A mapped user's one daemon socket (`users.yaml`, `#agent-tools` 31/32).
    pub const USER_DAEMON: OwnerSocketKind = OwnerSocketKind {
        noun: "daemon socket",
    };
}

/// First descriptor of a socket activation; the supervisor places the service's own listener there.
const LISTEN_FDS_START: RawFd = 3;

/// The most descriptors a handover carries; more is not the supervisor's doing.
const MAX_LISTEN_FDS: usize = 16;

/// `(os user, descriptor)` for each descriptor named `<prefix><os user>` — nothing at all unless the
/// variables were set for this process (`LISTEN_PID`) and the names account for exactly
/// `LISTEN_FDS` descriptors: a descriptor adopted for the wrong user would serve one user's sessions
/// on another's socket, so a mismatch has to mean "none".
pub fn descriptors_named(
    prefix: &str,
    my_pid: u32,
    listen_pid: Option<&str>,
    listen_fds: Option<&str>,
    listen_fdnames: Option<&str>,
) -> Vec<(String, RawFd)> {
    let ours = listen_pid.and_then(|pid| pid.parse::<u32>().ok()) == Some(my_pid);
    let count = listen_fds.and_then(|count| count.parse::<usize>().ok());
    let (true, Some(count), Some(names)) = (ours, count, listen_fdnames) else {
        return Vec::new();
    };
    let names: Vec<&str> = names.split(':').collect();
    if names.len() != count || count > MAX_LISTEN_FDS {
        return Vec::new();
    }
    names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let user = name.strip_prefix(prefix)?;
            (!user.is_empty()).then(|| (user.to_string(), LISTEN_FDS_START + index as RawFd))
        })
        .collect()
}

/// Why this daemon cannot hand `os_user` (uid `target_uid`) the `kind` socket it bound: it is not
/// privileged to `chown`, as when it runs as `tddy-supervisor`'s unprivileged child. The remedy is the
/// same for every kind — map the user in `users.yaml`, so the supervisor creates the socket — and it
/// names no `supervisor.yaml` key (`#agent-tools` 33/33: `host_sockets:` is a load error since #859).
pub fn not_privileged_to_hand_over(
    kind: OwnerSocketKind,
    euid: u32,
    os_user: &str,
    target_uid: u32,
) -> String {
    format!(
        "this daemon (uid {euid}) is not privileged to hand the socket to {os_user} \
         (uid {target_uid}) — as when it runs as tddy-supervisor's unprivileged child, which \
         cannot chown. Under the supervisor, map {os_user} in users.yaml: the supervisor then \
         creates their {} and hands it over. Until then a session of that user gets no {}",
        kind.noun, kind.noun
    )
}

/// Bind `path` for `os_user` with no window in which anyone else can reach it. See the module docs.
pub fn bind_owner_only(
    path: &Path,
    os_user: &str,
    kind: OwnerSocketKind,
) -> anyhow::Result<UnixListener> {
    bind_owner_only_on(&tddy_fs::DiskFs, path, os_user, kind)
}

/// [`bind_owner_only`] through the filesystem port.
pub fn bind_owner_only_on(
    fs: &dyn tddy_fs::Fs,
    path: &Path,
    os_user: &str,
    kind: OwnerSocketKind,
) -> anyhow::Result<UnixListener> {
    let target = crate::privilege_drop::resolve_pty_os_user(os_user).map_err(anyhow::Error::msg)?;
    let euid = unsafe { libc::geteuid() };
    let needs_chown = target.uid != euid;
    let (user_dir, run_dir) = socket_parent_dirs_on(fs, path)?;

    // Traversable but not listable by others: the user reaches its own subdirectory through it.
    let created_run = ensure_dir_on(fs, run_dir, 0o711, &[euid, target.uid], false)?;
    let created_user = ensure_dir_on(fs, user_dir, 0o700, &[euid, target.uid], true)?;
    // Only now, with the directory closed to everyone else, may anything exist inside it.
    if let Err(e) = clear_stale_socket_on(fs, path, &[euid, target.uid]) {
        undo_on(
            fs,
            path,
            user_dir,
            run_dir,
            created_user,
            created_run,
            false,
        );
        return Err(e);
    }
    let listener = match UnixListener::bind(path) {
        Ok(l) => l,
        Err(e) => {
            undo_on(
                fs,
                path,
                user_dir,
                run_dir,
                created_user,
                created_run,
                false,
            );
            return Err(anyhow::Error::new(e).context(format!("bind {}", path.display())));
        }
    };
    let finish = || -> anyhow::Result<()> {
        fs.set_mode(path, 0o600)
            .context("restrict the socket to its owner")?;
        if needs_chown {
            let not_privileged = || not_privileged_to_hand_over(kind, euid, os_user, target.uid);
            chown(path, target.uid, target.gid).with_context(not_privileged)?;
            chown(user_dir, target.uid, target.gid).with_context(not_privileged)?;
        }
        listener
            .set_nonblocking(true)
            .context("make the socket non-blocking")
    };
    if let Err(e) = finish() {
        undo_on(fs, path, user_dir, run_dir, created_user, created_run, true);
        return Err(e.context(format!(
            "refusing to serve {os_user}'s {} with wider access than theirs",
            kind.noun
        )));
    }
    Ok(listener)
}

fn socket_parent_dirs_on<'a>(
    fs: &dyn tddy_fs::Fs,
    path: &'a Path,
) -> anyhow::Result<(&'a Path, &'a Path)> {
    let user_dir = path.parent().context("socket path has no directory")?;
    let run_dir = user_dir
        .parent()
        .context("socket path has no run directory")?;
    let data_dir = run_dir
        .parent()
        .context("socket path has no data directory")?;
    let data_dir_exists = fs
        .metadata_follow(data_dir)
        .is_ok_and(|meta| meta.kind == tddy_fs::FsKind::Dir);
    if !data_dir_exists {
        bail!("data dir {} does not exist", data_dir.display());
    }
    Ok((user_dir, run_dir))
}

/// Remove what a failed bind created, so a refusal leaves nothing a later start could trust.
pub fn undo(
    path: &Path,
    user_dir: &Path,
    run_dir: &Path,
    created_user: bool,
    created_run: bool,
    bound: bool,
) {
    undo_on(
        &tddy_fs::DiskFs,
        path,
        user_dir,
        run_dir,
        created_user,
        created_run,
        bound,
    )
}

/// [`undo`] through the filesystem port.
pub fn undo_on(
    fs: &dyn tddy_fs::Fs,
    path: &Path,
    user_dir: &Path,
    run_dir: &Path,
    created_user: bool,
    created_run: bool,
    bound: bool,
) {
    if bound {
        let _ = fs.remove_file(path);
    }
    if created_user {
        let _ = fs.remove_dir(user_dir);
    }
    if created_run {
        let _ = fs.remove_dir(run_dir);
    }
}

/// Make `dir` exist as a real directory with exactly `mode`, narrowing an existing one **before**
/// the caller puts anything in it. `Ok(true)` when this call created it.
pub fn ensure_dir(
    dir: &Path,
    mode: u32,
    allowed_owners: &[u32],
    must_narrow: bool,
) -> anyhow::Result<bool> {
    ensure_dir_on(&tddy_fs::DiskFs, dir, mode, allowed_owners, must_narrow)
}

/// [`ensure_dir`] through the filesystem port.
pub fn ensure_dir_on(
    fs: &dyn tddy_fs::Fs,
    dir: &Path,
    mode: u32,
    allowed_owners: &[u32],
    must_narrow: bool,
) -> anyhow::Result<bool> {
    let created = match fs.metadata(dir) {
        Ok(meta) => {
            if meta.kind != tddy_fs::FsKind::Dir {
                bail!("{} exists and is not a directory", dir.display());
            }
            if !meta.uid.is_some_and(|uid| allowed_owners.contains(&uid)) {
                bail!(
                    "{} is owned by uid {}, which is neither this daemon nor the session's user",
                    dir.display(),
                    meta.uid
                        .map(|uid| uid.to_string())
                        .unwrap_or_else(|| "unknown".to_string())
                );
            }
            false
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Born at exactly `mode`, never wider: the mode rides on the creation itself, so
            // there is no window in which the directory is listable at the process umask.
            fs.create_dir_all_with_mode(dir, mode)
                .with_context(|| format!("create {}", dir.display()))?;
            true
        }
        Err(e) => return Err(anyhow::Error::new(e).context(format!("stat {}", dir.display()))),
    };
    // The umask may have removed bits the user needs (`x` on the run dir); an old directory may
    // carry more than it should. Both are set explicitly rather than trusted.
    let current = fs.metadata_follow(dir)?.mode.map(|mode| mode & 0o7777);
    if current != Some(mode) || must_narrow {
        fs.set_mode(dir, mode)
            .with_context(|| format!("set {} to {mode:o}", dir.display()))?;
    }
    Ok(created)
}

/// Remove a socket file a dead daemon left — and only that: it must be a socket, owned by us or the
/// target user, with nothing listening on it.
pub fn clear_stale_socket(path: &Path, allowed_owners: &[u32]) -> anyhow::Result<()> {
    clear_stale_socket_on(&tddy_fs::DiskFs, path, allowed_owners)
}

/// [`clear_stale_socket`] through the filesystem port.
pub fn clear_stale_socket_on(
    fs: &dyn tddy_fs::Fs,
    path: &Path,
    allowed_owners: &[u32],
) -> anyhow::Result<()> {
    let meta = match fs.metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(anyhow::Error::new(e).context(format!("stat {}", path.display()))),
    };
    if meta.kind != tddy_fs::FsKind::Socket {
        bail!(
            "{} exists and is not a socket; not removing it",
            path.display()
        );
    }
    if !meta.uid.is_some_and(|uid| allowed_owners.contains(&uid)) {
        bail!(
            "{} is a socket owned by uid {}; not removing it",
            path.display(),
            meta.uid
                .map(|uid| uid.to_string())
                .unwrap_or_else(|| "unknown".to_string())
        );
    }
    match std::os::unix::net::UnixStream::connect(path) {
        Ok(_) => bail!(
            "something is already listening on {}; not taking it over",
            path.display()
        ),
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => fs
            .remove_file(path)
            .with_context(|| format!("remove stale {}", path.display())),
        Err(e) => Err(anyhow::Error::new(e).context(format!(
            "cannot tell whether {} is live; not removing it",
            path.display()
        ))),
    }
}

pub fn chown(path: &Path, uid: u32, gid: u32) -> anyhow::Result<()> {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
        .context("path is not a C string")?;
    // SAFETY: `c_path` outlives the call.
    if unsafe { libc::chown(c_path.as_ptr(), uid, gid) } != 0 {
        return Err(anyhow::Error::new(std::io::Error::last_os_error())
            .context(format!("give {} to uid {uid}", path.display())));
    }
    Ok(())
}

/// Take ownership of `fd` as `os_user`'s socket of `kind`, if it is one. Closed otherwise.
pub fn adopt_descriptor(
    os_user: &str,
    fd: RawFd,
    kind: OwnerSocketKind,
) -> Option<(UnixListener, PathBuf)> {
    adopt_descriptor_on(&tddy_fs::DiskFs, os_user, fd, kind)
}

/// [`adopt_descriptor`] through the filesystem port.
pub fn adopt_descriptor_on(
    fs: &dyn tddy_fs::Fs,
    os_user: &str,
    fd: RawFd,
    kind: OwnerSocketKind,
) -> Option<(UnixListener, PathBuf)> {
    let noun = kind.noun;
    // SAFETY: only reads the descriptor's flags; `EBADF` says it is not open, in which case there is
    // nothing to own and nothing may be closed.
    if unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 {
        log::error!(
            target: "tddy_daemon_kernel::owner_socket",
            "descriptor {fd} announced as {os_user}'s {noun} is not open; ignoring it"
        );
        return None;
    }
    // SAFETY: the descriptor is open, and the supervisor handed it to this process alone (the caller
    // matched `LISTEN_PID` to this pid), so nothing else will close it.
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    // Not for the daemon's own children: a tool session must not inherit a listener that is not its.
    // SAFETY: setting a flag on a descriptor this function owns.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        log::error!(
            target: "tddy_daemon_kernel::owner_socket",
            "{os_user}'s {noun} (descriptor {fd}): cannot set close-on-exec: {}",
            std::io::Error::last_os_error()
        );
        return None;
    }
    let listener = UnixListener::from(owned);
    match vet_on(fs, os_user, &listener) {
        Ok(path) => Some((listener, path)),
        Err(why) => {
            log::error!(
                target: "tddy_daemon_kernel::owner_socket",
                "not serving the inherited descriptor {fd} as {os_user}'s {noun}: {why}"
            );
            None
        }
    }
}

/// The path `listener` is bound at, once it is shown to be `os_user`'s and nobody else's.
pub fn vet(os_user: &str, listener: &UnixListener) -> Result<PathBuf, String> {
    vet_on(&tddy_fs::DiskFs, os_user, listener)
}

/// [`vet`] through the filesystem port.
///
/// Where the path can be stat-ed, every fact is read from it, as ever. Where it cannot —
/// the socket a supervisor hands over sits inside its user's `0700` directory, which
/// this unprivileged daemon may not traverse — the owner is read from the **descriptor**
/// instead (`fstat` reports the creating uid truthfully; its mode bits are always `0777`
/// for a socket and say nothing). The mode guarantee in that case is the supervisor's:
/// it alone could hand this process the descriptor, and it binds the socket owner-only
/// in an owner-only directory. A genuine socket is therefore never refused for this
/// daemon's lack of privilege rather than its own properties.
pub fn vet_on(
    fs: &dyn tddy_fs::Fs,
    os_user: &str,
    listener: &UnixListener,
) -> Result<PathBuf, String> {
    require_listening(listener)?;
    let address = listener
        .local_addr()
        .map_err(|e| format!("it is not a bound unix socket: {e}"))?;
    let path = address
        .as_pathname()
        .ok_or("it is not bound to a path")?
        .to_path_buf();
    let target = crate::privilege_drop::resolve_pty_os_user(os_user)?;
    let (owner_uid, mode) = match fs.metadata(&path) {
        Ok(file) => {
            if file.kind != tddy_fs::FsKind::Socket {
                return Err(format!("{} is not a socket", path.display()));
            }
            (
                file.uid
                    .ok_or_else(|| format!("{} has no owner", path.display()))?,
                file.mode.unwrap_or(0),
            )
        }
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            (descriptor_owner_mode(listener)?.0, 0)
        }
        Err(e) => {
            return Err(format!("cannot stat its path {}: {e}", path.display()));
        }
    };
    if owner_uid != target.uid {
        return Err(format!(
            "{} is owned by uid {}, not by {os_user} (uid {})",
            path.display(),
            owner_uid,
            target.uid
        ));
    }
    if mode & 0o077 != 0 {
        return Err(format!(
            "{} is accessible to more than its owner (mode {:o})",
            path.display(),
            mode & 0o7777
        ));
    }
    Ok(path)
}

/// The owning uid and permission bits of the socket `listener` is bound to, from the
/// descriptor itself.
#[cfg(unix)]
fn descriptor_owner_mode(listener: &UnixListener) -> Result<(u32, u32), String> {
    use std::os::fd::AsRawFd as _;
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `stat` is a live, zeroed buffer of the size `fstat` writes.
    if unsafe { libc::fstat(listener.as_raw_fd(), &mut stat) } != 0 {
        return Err(format!(
            "cannot stat its descriptor: {}",
            std::io::Error::last_os_error()
        ));
    }
    if stat.st_mode & libc::S_IFMT != libc::S_IFSOCK {
        return Err("it is not a socket".to_string());
    }
    // `st_mode` is `u16` on macOS and `u32` on Linux: widen only where it is not already.
    #[cfg(target_os = "macos")]
    let mode = u32::from(stat.st_mode);
    #[cfg(not(target_os = "macos"))]
    let mode = stat.st_mode;
    Ok((stat.st_uid, mode))
}

/// Refuse a socket that is not listening. Asked of the kernel with `SO_ACCEPTCONN`, which Linux
/// answers for unix sockets and Darwin does not (`ENOPROTOOPT`): there the owner and mode checks
/// below carry the vetting, and a socket that does not listen ends the server that tries to accept
/// on it, which is reported when the next session asks for it.
#[cfg(target_os = "linux")]
pub fn require_listening(listener: &UnixListener) -> Result<(), String> {
    let mut accepting: libc::c_int = 0;
    let mut length = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
    // SAFETY: `accepting` and `length` are live locals of the sizes passed.
    let read = unsafe {
        libc::getsockopt(
            std::os::fd::AsRawFd::as_raw_fd(listener),
            libc::SOL_SOCKET,
            libc::SO_ACCEPTCONN,
            (&mut accepting as *mut libc::c_int).cast(),
            &mut length,
        )
    };
    if read != 0 || accepting == 0 {
        return Err("it is not a listening socket".to_string());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn require_listening(_listener: &UnixListener) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::path::Path;
    use tddy_fs::FsMetadata;

    #[test]
    fn a_refusal_to_hand_over_a_host_session_socket_names_users_yaml_and_no_supervisor_key() {
        // Given / When the embedded host's bind of alice's host-session socket cannot chown
        let refusal =
            not_privileged_to_hand_over(OwnerSocketKind::HOST_SESSION, 990, "alice", 1001);

        // Then it points the operator at users.yaml, never at a key supervisor.yaml refuses
        assert!(
            refusal.contains("users.yaml")
                && refusal.contains("alice")
                && !refusal.contains("host_sockets")
                && !refusal.contains("supervisor.yaml"),
            "got {refusal}"
        );
    }

    #[test]
    fn both_socket_kinds_give_the_same_remedy() {
        // Given / When
        let remedies = [OwnerSocketKind::HOST_SESSION, OwnerSocketKind::USER_DAEMON].map(|kind| {
            not_privileged_to_hand_over(kind, 990, "alice", 1001).replace(kind.noun, "<socket>")
        });

        // Then
        assert_eq!(remedies[0], remedies[1]);
    }

    /// An fs that cannot stat any path — the unprivileged daemon facing another user's
    /// `0700` socket directory — delegating everything else to the disk.
    #[derive(Debug)]
    struct PathBlindFs;

    impl tddy_fs::Fs for PathBlindFs {
        fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
            tddy_fs::DiskFs.read(path)
        }
        fn read_to_string(&self, path: &Path) -> io::Result<String> {
            tddy_fs::DiskFs.read_to_string(path)
        }
        fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
            tddy_fs::DiskFs.write(path, contents)
        }
        fn create_new(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
            tddy_fs::DiskFs.create_new(path, contents)
        }
        fn create_new_with_mode(&self, path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
            tddy_fs::DiskFs.create_new_with_mode(path, contents, mode)
        }
        fn append(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
            tddy_fs::DiskFs.append(path, contents)
        }
        fn write_atomic(&self, path: &Path, contents: &[u8], mode: Option<u32>) -> io::Result<()> {
            tddy_fs::DiskFs.write_atomic(path, contents, mode)
        }
        fn create_dir_all_with_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
            tddy_fs::DiskFs.create_dir_all_with_mode(path, mode)
        }
        fn create_dir_all(&self, path: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.create_dir_all(path)
        }
        fn hard_link(&self, original: &Path, link: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.hard_link(original, link)
        }
        fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.copy(from, to)
        }
        fn remove_file(&self, path: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.remove_file(path)
        }
        fn remove_dir(&self, path: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.remove_dir(path)
        }
        fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.remove_dir_all(path)
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            tddy_fs::DiskFs.rename(from, to)
        }
        fn metadata_follow(&self, path: &Path) -> io::Result<FsMetadata> {
            tddy_fs::DiskFs.metadata_follow(path)
        }
        fn metadata(&self, _path: &Path) -> io::Result<FsMetadata> {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        }
        fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
            tddy_fs::DiskFs.read_dir(path)
        }
        fn set_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
            tddy_fs::DiskFs.set_mode(path, mode)
        }
        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            tddy_fs::DiskFs.canonicalize(path)
        }
    }

    fn this_os_user() -> String {
        std::process::Command::new("id")
            .arg("-un")
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .expect("id -un")
    }

    #[test]
    fn a_handed_over_socket_is_adopted_when_its_path_cannot_be_statted() {
        use std::os::fd::IntoRawFd;
        use std::os::unix::fs::PermissionsExt;
        // Given a genuine per-user socket of this user, handed over as a descriptor, on a
        // filesystem whose path the daemon may not stat
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("daemon.sock");
        let listener = UnixListener::bind(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let fd = listener.into_raw_fd();

        // When it is adopted through the blind filesystem
        let adopted = adopt_descriptor_on(
            &PathBlindFs,
            &this_os_user(),
            fd,
            OwnerSocketKind::USER_DAEMON,
        );

        // Then it is served, not closed
        assert!(
            adopted.is_some(),
            "a genuine handed-over socket should be adopted without stat-ing its path"
        );
    }

    #[test]
    fn a_handed_over_socket_of_another_user_is_still_refused() {
        use std::os::fd::IntoRawFd;
        use std::os::unix::fs::PermissionsExt;
        // Given a genuine socket of this user, handed over as root's
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("daemon.sock");
        let listener = UnixListener::bind(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let fd = listener.into_raw_fd();

        // When it is adopted as another user through the blind filesystem
        let adopted = adopt_descriptor_on(&PathBlindFs, "root", fd, OwnerSocketKind::USER_DAEMON);

        // Then it is refused: the descriptor's owner is not that user
        assert!(
            adopted.is_none(),
            "a socket whose descriptor is another user's must not be adopted"
        );
    }

    #[cfg(target_os = "linux")]
    fn is_root() -> bool {
        // SAFETY: reads this process's own credentials.
        unsafe { libc::geteuid() == 0 }
    }

    /// `nobody`'s socket as the root supervisor makes it: bound by root, `0600`, path and `0700`
    /// directory chowned to `nobody` — and, when `descriptor_too`, the socket itself as well.
    #[cfg(target_os = "linux")]
    fn a_supervisor_made_socket_for_nobody(
        root: &Path,
        descriptor_too: bool,
    ) -> std::os::fd::RawFd {
        use std::os::fd::{AsRawFd, IntoRawFd};
        use std::os::unix::fs::PermissionsExt;
        let nobody = crate::privilege_drop::resolve_pty_os_user("nobody").expect("`nobody`");
        let directory = root.join("nobody");
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("daemon.sock");
        let listener = UnixListener::bind(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::lchown(&path, Some(nobody.uid), Some(nobody.gid)).unwrap();
        std::os::unix::fs::chown(&directory, Some(nobody.uid), Some(nobody.gid)).unwrap();
        if descriptor_too {
            // SAFETY: the descriptor is open for the duration of the call.
            let given = unsafe { libc::fchown(listener.as_raw_fd(), nobody.uid, nobody.gid) };
            assert_eq!(given, 0, "fchown the listener");
        }
        listener.into_raw_fd()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_handed_over_socket_whose_descriptor_is_its_users_is_adopted() {
        // Given nobody's socket, its descriptor given to nobody, on a path the daemon may not stat
        if !is_root() {
            return; // only root can make a socket for another account
        }
        let dir = tempfile::tempdir().unwrap();
        let fd = a_supervisor_made_socket_for_nobody(dir.path(), true);

        // When
        let adopted = adopt_descriptor_on(&PathBlindFs, "nobody", fd, OwnerSocketKind::USER_DAEMON);

        // Then
        assert!(adopted.is_some(), "nobody's own socket should be adopted");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_handed_over_socket_whose_descriptor_is_roots_is_refused_though_its_path_is_the_users() {
        // Given nobody's socket whose path alone was chowned — the descriptor is still root's
        if !is_root() {
            return; // only root can make a socket for another account
        }
        let dir = tempfile::tempdir().unwrap();
        let fd = a_supervisor_made_socket_for_nobody(dir.path(), false);

        // When
        let adopted = adopt_descriptor_on(&PathBlindFs, "nobody", fd, OwnerSocketKind::USER_DAEMON);

        // Then the vet stays strict: what the descriptor reports is what is trusted
        assert!(
            adopted.is_none(),
            "a socket whose descriptor is root's must not be adopted as nobody's"
        );
    }
}
