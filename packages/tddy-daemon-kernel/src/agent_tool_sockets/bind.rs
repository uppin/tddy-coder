use crate::agent_tool_sockets::user_socket_path_for_user;
use crate::agent_tool_sockets::AgentToolSocketPlacement;
use crate::agent_tool_sockets::MAX_SOCKET_PATH_BYTES;
use crate::agent_tool_sockets::USER_SOCKET_FD_NAME_PREFIX;
use crate::owner_socket::OwnerSocketKind;
use crate::owner_socket::{self};
use anyhow::{bail, Context};
use std::os::fd::RawFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

/// `(os user, descriptor)` for each `user.<os user>` socket the `LISTEN_*` variables announce
/// (`#agent-tools` 31/32) — nothing unless they were set for this process (`LISTEN_PID`) and the
/// names account for exactly `LISTEN_FDS` descriptors.
pub fn user_socket_fds(
    my_pid: u32,
    listen_pid: Option<&str>,
    listen_fds: Option<&str>,
    listen_fdnames: Option<&str>,
) -> Vec<(String, RawFd)> {
    owner_socket::descriptors_named(
        USER_SOCKET_FD_NAME_PREFIX,
        my_pid,
        listen_pid,
        listen_fds,
        listen_fdnames,
    )
}

/// A listener the supervisor created for one OS user, vetted (owner and mode) and ready to serve.
#[derive(Debug)]
pub struct InheritedAgentToolSocket {
    pub os_user: String,
    pub listener: UnixListener,
    pub path: PathBuf,
}

/// The merged per-user daemon sockets this process was handed, according to its own environment
/// (`user.<os user>`, `#agent-tools` 31/32).
///
/// Call it once, before anything else reads or clears the `LISTEN_*` variables — the daemon's own
/// listener adoption removes them.
pub fn adopt_user_sockets_from_environment() -> Vec<InheritedAgentToolSocket> {
    let variable = |name: &str| std::env::var(name).ok();
    adopt_user_descriptors(user_socket_fds(
        std::process::id(),
        variable("LISTEN_PID").as_deref(),
        variable("LISTEN_FDS").as_deref(),
        variable("LISTEN_FDNAMES").as_deref(),
    ))
}

/// Adopt each `(os user, descriptor)` that is that user's one daemon socket; close the rest.
pub fn adopt_user_descriptors(descriptors: Vec<(String, RawFd)>) -> Vec<InheritedAgentToolSocket> {
    adopt_user_descriptors_on(&tddy_fs::DiskFs, descriptors)
}

/// [`adopt_user_descriptors`] through the filesystem port.
pub fn adopt_user_descriptors_on(
    fs: &dyn tddy_fs::Fs,
    descriptors: Vec<(String, RawFd)>,
) -> Vec<InheritedAgentToolSocket> {
    descriptors
        .into_iter()
        .filter_map(|(os_user, fd)| {
            let (listener, path) =
                owner_socket::adopt_descriptor_on(fs, &os_user, fd, OwnerSocketKind::USER_DAEMON)?;
            Some(InheritedAgentToolSocket {
                os_user,
                listener,
                path,
            })
        })
        .collect()
}

pub(super) fn acquire_agent_tool_socket_on(
    fs: &dyn tddy_fs::Fs,
    os_user: &str,
    data_dir: &Path,
    inherited: Option<Option<InheritedAgentToolSocket>>,
    placement: AgentToolSocketPlacement,
) -> anyhow::Result<(PathBuf, UnixListener, bool)> {
    let supervised = placement == AgentToolSocketPlacement::Supervised;
    let (path, listener, bound_here) = match inherited {
        Some(Some(socket)) => {
            socket
                .listener
                .set_nonblocking(true)
                .context("make the inherited socket non-blocking")?;
            (socket.path, socket.listener, false)
        }
        // The supervisor made this socket and only it can make another.
        Some(None) if supervised => bail!(
            "the daemon socket tddy-supervisor created for {os_user} is gone or no longer \
                 accepting; map the user in users.yaml and restart tddy-supervisor to recreate it"
        ),
        Some(None) => bail!(
            "the agent-tool socket tddy-supervisor created for {os_user} is gone or no longer \
                 accepting; it can only be recreated by restarting tddy-supervisor"
        ),
        None if supervised => bail!(
            "no daemon socket was handed over for {os_user}: a supervised daemon derives no \
                 socket path of its own — map the user in users.yaml, and the supervisor will \
                 create their socket and hand it over on the next start"
        ),
        None if placement == AgentToolSocketPlacement::Embedded => {
            let (path, listener) = bind_embedded_socket_on(fs)?;
            (path, listener, true)
        }
        None => {
            let path = user_socket_path_for_user(data_dir, os_user)?;
            let listener =
                owner_socket::bind_owner_only_on(fs, &path, os_user, OwnerSocketKind::USER_DAEMON)?;
            (path, listener, true)
        }
    };
    Ok((path, listener, bound_here))
}

/// Bind this embedded instance's next socket ([`crate::next_embedded_socket_path`]), owner-only,
/// once the sockets of instances that are gone are cleared. The path is this instance's alone, so a
/// file already there is one a dead process with this pid left — cleared only if nothing listens.
fn bind_embedded_socket_on(fs: &dyn tddy_fs::Fs) -> anyhow::Result<(PathBuf, UnixListener)> {
    crate::agent_tool_socket::clear_dead_instances_sockets_on(fs);
    let path = crate::next_embedded_socket_path();
    if path.as_os_str().len() > MAX_SOCKET_PATH_BYTES {
        bail!(
            "agent-tool socket path {} is too long for a unix socket ({} > \
             {MAX_SOCKET_PATH_BYTES} bytes); use a shorter TMPDIR",
            path.display(),
            path.as_os_str().len()
        );
    }
    // SAFETY: reads this process's own credentials.
    owner_socket::clear_stale_socket_on(fs, &path, &[unsafe { libc::geteuid() }])?;
    let listener = UnixListener::bind(&path)
        .with_context(|| format!("bind the agent-tool socket {}", path.display()))?;
    fs.set_mode(&path, 0o600)
        .with_context(|| format!("restrict {} to its owner", path.display()))?;
    listener
        .set_nonblocking(true)
        .context("make the agent-tool socket non-blocking")?;
    Ok((path, listener))
}
