//! Opening a terminal of this host as one of its OS users, where this process may not become that
//! user.

use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use async_trait::async_trait;
use tddy_task_api::api::TaskStatus;

/// A terminal to open as another OS user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTerminalRequest {
    /// The OS user the terminal runs as.
    pub os_user: String,
    /// The program and its arguments, each passed verbatim.
    pub argv: Vec<String>,
    /// The environment of the program.
    pub env: BTreeMap<String, String>,
    /// Where the program starts.
    pub working_dir: Option<PathBuf>,
    /// The height the terminal opens at.
    pub rows: u16,
    /// The width the terminal opens at.
    pub cols: u16,
}

/// A live terminal: its process, and the PTY master, which is the caller's to own.
#[derive(Debug)]
pub struct UserTerminal {
    /// The terminal's process.
    pub pid: u32,
    /// The master side of the terminal's PTY.
    pub master_fd: OwnedFd,
}

/// Opens terminals as OS users this process may not become. A terminal that cannot be opened is an
/// `Err` naming the cause, never one running as this process's own user instead.
#[async_trait]
pub trait UserTerminals: std::fmt::Debug + Send + Sync {
    /// The socket of the supervisor that opens them, or `None` on an unsupervised host.
    fn supervisor_socket(&self) -> Option<PathBuf>;

    /// Open the terminal `request` describes.
    async fn open(&self, request: UserTerminalRequest) -> anyhow::Result<UserTerminal>;

    /// Wait until the terminal's process has ended, and say how.
    async fn wait_for_exit(&self, pid: u32) -> TaskStatus;

    /// Ask for the terminal's process to be stopped.
    async fn stop(&self, pid: u32);
}
