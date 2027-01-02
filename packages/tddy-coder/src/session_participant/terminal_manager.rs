//! Per-session terminal manager for the coder participant — bash "tabs" backed by the injected
//! [`PtySpawner`].
//!
//! The coder already runs as the target OS user, so terminals spawn the user's login shell
//! (fallback `/bin/bash`) in the session worktree with no impersonation. Mirrors the daemon's design
//! (`cli_session_manager`): a rolling capture buffer for replay to late subscribers, a broadcast
//! fan-out of live output, and OSC-resize interception on the input path. Started terminals get a
//! fresh UUIDv7 id (never the reserved [`MAIN_TERMINAL_ID`]) and kind `"bash"`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use tddy_pty_api::api::{PtyEnvBase, PtyReady, PtyRegistry, PtySpawnSpec, PtySpawner};
use tddy_pty_terminal::strip_resize;
use tddy_task_api::api::{TaskChannel, TaskId, Tasks};
use tddy_task_terminal::TerminalCapture;
use tokio::sync::{broadcast, mpsc, watch, RwLock};

/// Reserved terminal id for a session's original (agent) terminal. It is not managed here — it is
/// torn down via Delete/Signal on the daemon — so stopping it via `StopTerminalSession` is rejected.
///
/// Re-exported from `tddy-terminal-rpc` rather than declared again: the reserved id is part of the
/// terminal wire contract both this process and the daemon answer on, and two declarations of it
/// are two things to keep equal.
pub use tddy_terminal_rpc_api::api::MAIN_TERMINAL_ID;

/// Handle to a running shell in a PTY.
///
/// Output flows through the task's PTY channel: `stdout_tx` fans out live bytes and `capture`
/// holds a rolling replay buffer for late subscribers. Resize is applied via the shared
/// [`PtyRegistry`], keyed by the owning task.
pub struct PtyHandle {
    pub terminal_id: String,
    pub kind: String,
    pub pid: u32,
    stdin_tx: mpsc::UnboundedSender<Bytes>,
    pub stdout_tx: broadcast::Sender<Bytes>,
    pub capture: Arc<Mutex<TerminalCapture>>,
    pub pty_done: watch::Receiver<bool>,
    task_id: TaskId,
    pty_registry: PtyRegistry,
    /// Shared per-terminal I/O channel — the input-offset ACK state lives here so an ACK published
    /// by the input path is visible to an already-open `StreamTerminalOutput` bridge.
    channel: Arc<TaskChannel>,
}

impl PtyHandle {
    /// Resize the PTY to the given dimensions (SIGWINCH), updating the stored size.
    pub async fn resize(&self, rows: u16, cols: u16) {
        self.pty_registry.resize(&self.task_id, rows, cols).await;
    }

    /// Forward input to the PTY stdin, intercepting an embedded OSC resize escape, and acknowledge
    /// the client's cumulative `input_offset`.
    ///
    /// When `\x1b]resize;{cols};{rows}\x07` is found, the PTY is resized and the escape bytes are
    /// not forwarded to the shell. Mirrors the daemon's input handling so resize works over the
    /// unary `SendTerminalInput` transport. `input_offset` (0 = unset) advances the shared applied
    /// offset; when it advances, the new value is published to `StreamTerminalOutput` subscribers.
    /// Stripped resize bytes are still counted (the client counted them), matching its accounting.
    pub fn send_input(&self, data: Bytes, input_offset: u64) {
        let (resize, remaining) = strip_resize(&data);
        if let Some((cols, rows)) = resize {
            let pty_registry = self.pty_registry.clone();
            let task_id = self.task_id.clone();
            tokio::spawn(async move {
                pty_registry.resize(&task_id, rows, cols).await;
            });
        }
        if !remaining.is_empty() {
            let _ = self.stdin_tx.send(remaining);
        }
        self.channel.acknowledge_input(input_offset);
    }

    /// Subscribe to applied-input-offset changes — the ACK source for `StreamTerminalOutput`.
    pub fn subscribe_acked_offset(&self) -> watch::Receiver<u64> {
        self.channel.subscribe_acked_offset()
    }
}

/// Manages a session's started bash terminals, keyed by `terminal_id`.
pub struct TerminalManager {
    tasks: Arc<dyn Tasks>,
    pty: Arc<dyn PtySpawner>,
    pty_registry: PtyRegistry,
    terminals: Arc<RwLock<HashMap<String, Arc<PtyHandle>>>>,
}

impl TerminalManager {
    /// A manager spawning its terminals on `tasks` — the task source the wiring hands the
    /// session participant — through `pty`, the wiring's spawner.
    pub fn new(tasks: Arc<dyn Tasks>, pty: Arc<dyn PtySpawner>) -> Self {
        Self {
            tasks,
            pty,
            pty_registry: PtyRegistry::new(),
            terminals: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Start a bash terminal (`shell_path`, the user's login shell resolved at the RPC layer) in
    /// `worktree_path`. Returns the handle with a fresh `terminal_id` and kind `"bash"`.
    pub async fn start_terminal(
        &self,
        session_id: &str,
        worktree_path: PathBuf,
        shell_path: &str,
    ) -> anyhow::Result<Arc<PtyHandle>> {
        let terminal_id = uuid::Uuid::now_v7().to_string();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let spec = PtySpawnSpec {
            argv: vec![shell_path.to_string()],
            worktree_path,
            session_id: session_id.to_string(),
            terminal_id: terminal_id.clone(),
            kind: "bash".to_string(),
            env: Vec::new(),
            env_base: PtyEnvBase::Inherited,
            exit_code_in_output: None,
        };

        let task = self
            .pty
            .spawn_with_exit_hook(&*self.tasks, &self.pty_registry, spec, ready_tx, None)
            .await;
        let ready = ready_rx
            .await
            .map_err(|_| anyhow::anyhow!("PTY runtime did not signal ready"))?
            .map_err(|e| anyhow::anyhow!("PTY spawn failed: {e}"))?;

        let channel = task
            .channel("0")
            .ok_or_else(|| anyhow::anyhow!("PTY task missing channel 0"))?;
        let stdin_tx = channel
            .stdin_sender()
            .ok_or_else(|| anyhow::anyhow!("PTY channel missing stdin"))?;

        let pty_done_rx = spawn_terminal_done_watch(&task);

        let handle =
            self.build_terminal_handle(&terminal_id, &task, ready, channel, stdin_tx, pty_done_rx);

        self.terminals
            .write()
            .await
            .insert(terminal_id.clone(), Arc::clone(&handle));
        self.spawn_terminal_cleanup(terminal_id, task.id.clone());

        log::info!(
            target: "tddy_coder::session_participant",
            "terminal_manager: started session={} terminal={} pid={} task_id={}",
            session_id,
            handle.terminal_id,
            handle.pid,
            handle.task_id
        );

        Ok(handle)
    }

    fn build_terminal_handle(
        &self,
        terminal_id: &str,
        task: &Arc<tddy_task_api::api::TaskHandle>,
        ready: PtyReady,
        channel: Arc<TaskChannel>,
        stdin_tx: mpsc::UnboundedSender<Bytes>,
        pty_done_rx: watch::Receiver<bool>,
    ) -> Arc<PtyHandle> {
        Arc::new(PtyHandle {
            terminal_id: terminal_id.to_owned(),
            kind: "bash".to_string(),
            pid: ready.pid,
            stdin_tx,
            stdout_tx: channel.output_broadcast(),
            capture: channel.capture_arc(),
            pty_done: pty_done_rx,
            task_id: task.id.clone(),
            pty_registry: self.pty_registry.clone(),
            channel,
        })
    }

    /// Look up a started terminal by id.
    pub async fn get_terminal(&self, terminal_id: &str) -> Option<Arc<PtyHandle>> {
        self.terminals.read().await.get(terminal_id).cloned()
    }

    /// List all started terminals.
    pub async fn list_terminals(&self) -> Vec<Arc<PtyHandle>> {
        self.terminals.read().await.values().cloned().collect()
    }

    /// Stop a started terminal: cancel its task and remove it. Returns `true` if it existed.
    pub async fn stop_terminal(&self, terminal_id: &str) -> bool {
        let handle = self.terminals.write().await.remove(terminal_id);
        match handle {
            Some(h) => {
                self.tasks.cancel_task(&h.task_id).await;
                true
            }
            None => false,
        }
    }

    /// Remove the terminal from the index once its backing task reaches a terminal status, so a
    /// shell that exits on its own (e.g. `exit`) does not linger in the listing.
    fn spawn_terminal_cleanup(&self, terminal_id: String, task_id: TaskId) {
        let terminals = Arc::clone(&self.terminals);
        let tasks = Arc::clone(&self.tasks);
        tokio::spawn(async move {
            let task = match tasks.get(&task_id).await {
                Some(t) => t,
                None => return,
            };
            let mut status_rx = task.status_watch();
            loop {
                if status_rx.borrow().is_terminal() {
                    break;
                }
                if status_rx.changed().await.is_err() {
                    break;
                }
            }
            let mut reg = terminals.write().await;
            if reg.get(&terminal_id).is_some_and(|h| h.task_id == task_id) {
                reg.remove(&terminal_id);
            }
        });
    }
}

fn spawn_terminal_done_watch(task: &Arc<tddy_task_api::api::TaskHandle>) -> watch::Receiver<bool> {
    let (pty_done_tx, pty_done_rx) = watch::channel(false);
    let mut status_rx = task.status_watch();
    tokio::spawn(async move {
        loop {
            if status_rx.borrow().is_terminal() {
                let _ = pty_done_tx.send(true);
                break;
            }
            if status_rx.changed().await.is_err() {
                break;
            }
        }
    });
    pty_done_rx
}

/// Resolve the interactive login shell for the coder's own user.
///
/// Prefers the user's passwd `pw_shell`. The daemon / `./web-dev` (nix) environment frequently
/// exports a `$SHELL` pointing at a stripped Nix bash with no programmable completion, so a login
/// shell started from it floods the pane with `complete: command not found` /
/// `shopt: progcomp: invalid shell option name` from the user's completion rc. The passwd entry is
/// the user's real login shell. Falls back to `$SHELL`, then `/bin/bash`.
pub fn resolve_login_shell() -> String {
    #[cfg(unix)]
    let passwd_shell = passwd_login_shell();
    #[cfg(not(unix))]
    let passwd_shell: Option<String> = None;
    pick_shell(
        passwd_shell.as_deref(),
        std::env::var("SHELL").ok().as_deref(),
    )
}

/// Choose a shell: a usable passwd shell wins over `$SHELL` (which may be a Nix bash); `/bin/bash`
/// is the final fallback. Pure so the selection policy is unit-tested without the passwd database.
fn pick_shell(passwd_shell: Option<&str>, env_shell: Option<&str>) -> String {
    if let Some(s) = passwd_shell.map(str::trim).filter(|s| is_usable_shell(s)) {
        return s.to_string();
    }
    if let Some(s) = env_shell.map(str::trim).filter(|s| is_usable_shell(s)) {
        return s.to_string();
    }
    "/bin/bash".to_string()
}

/// A passwd/`$SHELL` value usable as an interactive shell — non-empty and not a login-disabling stub.
fn is_usable_shell(shell: &str) -> bool {
    !shell.is_empty() && !shell.ends_with("/nologin") && !shell.ends_with("/false")
}

/// The current user's login shell from the passwd database (`getpwuid_r(geteuid())`), or `None`
/// when the entry is missing or has no shell.
#[cfg(unix)]
fn passwd_login_shell() -> Option<String> {
    let mut passwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buf = vec![0u8; 16384];
    let mut result = std::ptr::null_mut();
    let uid = unsafe { libc::geteuid() };
    let ret = unsafe {
        libc::getpwuid_r(
            uid,
            passwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if ret != 0 || result.is_null() {
        return None;
    }
    let passwd = unsafe { &*result };
    if passwd.pw_shell.is_null() {
        return None;
    }
    let shell = unsafe { std::ffi::CStr::from_ptr(passwd.pw_shell) }
        .to_string_lossy()
        .into_owned();
    if shell.is_empty() {
        None
    } else {
        Some(shell)
    }
}

/// The OS user this coder process runs as, from the passwd database (`getpwuid_r(geteuid())`),
/// falling back to `$USER`.
///
/// The coder already runs as the target user — it never impersonates — so this is the whole of its
/// answer to "which OS user does this session's terminal belong to". It exists because
/// `terminal_session.TerminalSessionService` resolves the login shell *from a named user*, and
/// naming the current one there makes that lookup the same passwd entry
/// [`resolve_login_shell`] reads.
#[cfg(unix)]
#[must_use]
pub fn current_os_user() -> Option<String> {
    let mut passwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    // Generous, because a user in a large directory service can have a long entry; getpwuid_r
    // reports ERANGE rather than truncating, so a too-small buffer would just be a lookup failure.
    let mut buf = vec![0u8; 16384];
    let mut result = std::ptr::null_mut();
    // SAFETY: geteuid reads this process's own credentials and takes no arguments.
    let uid = unsafe { libc::geteuid() };
    // SAFETY: every pointer is to a live local, and `buf.len()` describes `buf` exactly.
    let ret = unsafe {
        libc::getpwuid_r(
            uid,
            passwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if ret == 0 && !result.is_null() {
        // SAFETY: `result` is non-null, so getpwuid_r filled `passwd` and pointed `result` at it.
        let passwd = unsafe { &*result };
        if !passwd.pw_name.is_null() {
            // SAFETY: `pw_name` was just checked non-null; it points at a NUL-terminated name
            // inside `buf`, which outlives the copy this makes.
            let name = unsafe { std::ffi::CStr::from_ptr(passwd.pw_name) }
                .to_string_lossy()
                .into_owned();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    std::env::var("USER").ok().filter(|name| !name.is_empty())
}

#[cfg(not(unix))]
#[must_use]
pub fn current_os_user() -> Option<String> {
    std::env::var("USER").ok().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{is_usable_shell, pick_shell};

    #[test]
    fn prefers_the_passwd_shell_over_a_nix_env_shell() {
        // Given the passwd login shell is the real /bin/bash and $SHELL is a stripped Nix bash
        let passwd = Some("/bin/bash");
        let env = Some("/nix/store/v8sa6r6q037ihghxfbwzjj4p59v2x0pv-bash-5.3p9/bin/bash");

        // When resolving the shell
        let shell = pick_shell(passwd, env);

        // Then the user's real login shell wins (the Nix bash lacks programmable completion)
        assert_eq!(shell, "/bin/bash");
    }

    #[test]
    fn falls_back_to_env_shell_when_passwd_is_unavailable() {
        // Given no passwd shell but a usable $SHELL
        // When resolving the shell
        // Then $SHELL is used
        assert_eq!(pick_shell(None, Some("/usr/bin/zsh")), "/usr/bin/zsh");
    }

    #[test]
    fn falls_back_to_bin_bash_when_nothing_usable_is_available() {
        // Given a login-disabling passwd shell and no $SHELL
        // When resolving the shell
        // Then the built-in default is used
        assert_eq!(pick_shell(Some("/usr/sbin/nologin"), None), "/bin/bash");
    }

    #[test]
    fn rejects_login_disabling_shells() {
        assert!(!is_usable_shell("/usr/sbin/nologin"));
        assert!(!is_usable_shell("/bin/false"));
        assert!(!is_usable_shell(""));
        assert!(is_usable_shell("/bin/bash"));
    }
}
