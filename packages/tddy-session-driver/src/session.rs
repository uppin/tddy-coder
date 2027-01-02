//! The driver's one session: launched through the daemon's own launch code, then read, typed into
//! and stopped.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tddy_actions_tools::TemplateParams;
use tddy_agent_launch::launch_manifest::{
    plan_target_agent, start_script_command, start_via_launch_script, LaunchManifest,
};
use tddy_agent_launch::remote_agent_launch::{
    launch_on_target, remote_agent_pid_file, RemoteLaunch, TargetTmux,
};
use tddy_agent_launch::spec_launch::{launch_host_pty, HostAgent, HostPtySession};
use tddy_agent_launch::tab_target_shell::{TabTarget, TabTargetShell};
use tddy_cli_sessions::api::ExitHook;
use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::{CliSessionManager, MAIN_TERMINAL_ID};
use tddy_cli_sessions::tmux_location::SharedTmuxLocation;
use tddy_coding_agent_specs::slots::{self, RenderedSlots, SlotInputs};
use tddy_remote_shell::{ExecRequest, LocalShell, RemoteShell};
use tddy_rpc::Status;
use tddy_task::{TaskStatus, TextGrid};

use crate::hooks::{HookRecord, SessionHooks};
use crate::key_prompt::{KeyPrompt, KEY_UNLOCK_STEP};

/// The session type the driver registers its terminal under.
const SESSION_TYPE: &str = "session-driver";
/// How often a wait reads the screen again.
const POLL: Duration = Duration::from_millis(200);
/// How long a stop waits for the terminal to end.
const STOP_GRACE: Duration = Duration::from_secs(10);
/// How many of the screen's last non-empty lines a failure quotes.
const LAST_OUTPUT_LINES: usize = 12;

/// Create (when missing) and canonicalize the driver's session directory,
/// `<base>/<session_id>`: the working directory of a remote target's client on this machine.
pub fn create_session_dir_on(
    fs: &dyn tddy_fs::Fs,
    base: &Path,
    session_id: &str,
) -> anyhow::Result<PathBuf> {
    let session_dir = base.join(session_id);
    fs.create_dir_all(&session_dir).map_err(|e| {
        anyhow::anyhow!(
            "create the session directory {}: {e}",
            session_dir.display()
        )
    })?;
    fs.canonicalize(&session_dir).map_err(anyhow::Error::from)
}

/// Everything a launch of the session needs, fixed by the driver's arguments.
pub struct LaunchSpec {
    pub agent: HostAgent,
    pub params: TemplateParams,
    /// The session's worktree on its target: the agent's working directory.
    pub worktree: PathBuf,
    /// The session's directory on this machine: the working directory of a remote target's client.
    pub session_dir: PathBuf,
    /// The shell that reaches the target; `None` runs the agent on this machine.
    pub shell: Option<Arc<dyn RemoteShell>>,
    /// Set on the agent on top of its spec's environment.
    pub env: Vec<(String, String)>,
    pub session_id: String,
    pub model: String,
    /// How long the agent must stay up for its start to count.
    pub startup_window: Duration,
    /// How long an agent on a remote target may take to be started there, the transport's connect
    /// time included.
    pub start_timeout: Duration,
    /// The terminal's size, which the screen is read at.
    pub rows: u16,
    pub cols: u16,
    /// Start through the target's installed launch script in one call (`tddy-start-session`), the
    /// agent in a tmux session there, instead of the many-call `launch_on_target`.
    pub launch_script: bool,
    /// The project's git remote, whose key the start settles on the target before the launch.
    pub git_url: Option<String>,
    /// How long a key prompt waits for its answer.
    pub key_prompt_wait: Duration,
}

/// The tmux session a script launch runs its agent in, and where it lives: what a stop ends.
struct ScriptRun {
    location: SharedTmuxLocation,
    tmux_session: String,
}

/// The driver's one target, as the tmux location of a script launch resolves it: whatever session
/// and subject it is asked for, the shell and worktree the driver was started with.
struct TheTarget {
    shell: Arc<dyn RemoteShell>,
    worktree: PathBuf,
}

impl TabTargetShell for TheTarget {
    fn target_of(&self, _session_dir: &Path, _subject: &str) -> Result<TabTarget, Status> {
        Ok(TabTarget {
            shell: Arc::clone(&self.shell),
            worktree: self.worktree.clone(),
        })
    }
}

/// Who a script launch's tmux location reaches the target as — the driver resolves nobody.
const DRIVER_SUBJECT: &str = "tddy-session-driver";

enum State {
    NotStarted,
    /// The launch is under way: a `start_session` is waiting on it.
    Starting,
    Started(Arc<PtyHandle>),
    /// The launch failed; what it said.
    Failed(String),
}

/// Whether a wait saw what it waited for, and the screen it last read.
pub struct Waited {
    pub matched: bool,
    pub exited: bool,
    pub grid: Option<TextGrid>,
}

/// The one session a driver runs.
pub struct DriverSession {
    spec: LaunchSpec,
    manager: Arc<CliSessionManager>,
    state: tokio::sync::Mutex<State>,
    /// The started session's hooks, when its agent's spec declares them.
    hooks: std::sync::OnceLock<Arc<SessionHooks>>,
    /// The start's passphrase prompt, answered over MCP.
    key_prompt: Arc<KeyPrompt>,
    /// The tmux session a script launch started, for the stop.
    script_run: std::sync::OnceLock<ScriptRun>,
}

/// What `read_hooks` answers: whether the session's hooks are followed, the hooks asked for, and
/// how many have arrived in all.
pub struct HooksRead {
    pub followed: bool,
    pub hooks: Vec<HookRecord>,
    pub next: usize,
}

impl DriverSession {
    pub fn new(spec: LaunchSpec) -> Self {
        let key_prompt = Arc::new(KeyPrompt::new(spec.key_prompt_wait));
        Self {
            spec,
            manager: Arc::new(
                CliSessionManager::new(std::sync::Arc::new(tddy_fs::DiskFs))
                    .with_pty_spawner(Arc::new(tddy_pty::NativePtySpawner)),
            ),
            state: tokio::sync::Mutex::new(State::NotStarted),
            hooks: std::sync::OnceLock::new(),
            key_prompt,
            script_run: std::sync::OnceLock::new(),
        }
    }

    /// The start's passphrase prompt.
    pub fn key_prompt(&self) -> &KeyPrompt {
        &self.key_prompt
    }

    /// Launch the session, refused when it was launched before. Answers how long the launch took,
    /// or what it failed with: for an agent that exited during the startup window, its last output.
    pub async fn start(&self) -> Result<Duration, String> {
        {
            let mut state = self.state.lock().await;
            if !matches!(*state, State::NotStarted) {
                return Err(
                    "the session was already started; a driver runs one session".to_string()
                );
            }
            // Released for the launch: `session_status` answers while it runs.
            *state = State::Starting;
        }
        let started = Instant::now();
        let launched = self.launch().await;
        let mut state = self.state.lock().await;
        match launched {
            Ok(handle) => {
                *state = State::Started(handle);
                Ok(started.elapsed())
            }
            Err(failure) => {
                *state = State::Failed(failure.clone());
                Err(failure)
            }
        }
    }

    /// Settle the key git uses for the project's remote on the target `shell` reaches, as a daemon
    /// start settles its clone's key: nothing for a start without `--git-url` or a remote not
    /// reached over SSH; a locked key missing from the target's agent is asked for through
    /// [`KeyPrompt`] and loaded there, the passphrase on `ssh-add`'s stdin only.
    async fn settle_the_git_key(&self, shell: &dyn RemoteShell) -> Result<(), String> {
        let Some(git_url) = &self.spec.git_url else {
            return Ok(());
        };
        let operator = std::env::var("USER").unwrap_or_else(|_| DRIVER_SUBJECT.to_string());
        let prompting = tddy_ssh_key::KeyPrompting::AskOperator {
            operator: &operator,
            asker: self.key_prompt.as_ref(),
            wait: tddy_ssh_key::PromptWait::Within(self.spec.key_prompt_wait),
            context: tddy_ssh_key::PromptContext {
                session_id: Some(self.spec.session_id.clone()),
                operation: tddy_ssh_key::KeyOperation::Clone,
            },
        };
        let loading = tddy_ssh_key::KeyLoading {
            lifetime: tddy_ssh_key::KeyLifetime::default(),
            site: tddy_ssh_key::KeySite::Target,
        };
        tddy_ssh_key::settle_git_key(shell, git_url, prompting, &loading)
            .await
            .map(|_| ())
            .map_err(|refusal| format!("the git key for {git_url} is not usable: {refusal}"))
    }

    async fn launch(&self) -> Result<Arc<PtyHandle>, String> {
        let spec = &self.spec;
        // A target's shell, or this machine's: the hook log lives where the agent runs, and is
        // followed through the same port either way.
        let hook_shell: Arc<dyn RemoteShell> = match &spec.shell {
            Some(shell) => Arc::clone(shell),
            None => Arc::new(LocalShell::new()),
        };
        self.settle_the_git_key(hook_shell.as_ref()).await?;
        let hooks = SessionHooks::wired(&spec.agent.spec, hook_shell, &spec.worktree).await?;
        let launched = self.launch_with(hooks.as_ref()).await;
        match (&launched, hooks) {
            (Ok(_), Some(hooks)) => {
                hooks.follow(&spec.session_id, &spec.worktree);
                let _ = self.hooks.set(Arc::new(hooks));
            }
            // A start that failed leaves no log behind; its follower was never registered.
            (Err(_), Some(hooks)) => hooks.remove_log(&spec.worktree).await,
            (_, None) => {}
        }
        launched
    }

    /// The session's slots: its hooks, rendered as a daemon start on a target renders them, or
    /// none for an agent without hooks.
    fn slots(&self, hooks: Option<&SessionHooks>) -> Result<RenderedSlots, String> {
        let Some(hooks) = hooks else {
            return Ok(RenderedSlots::default());
        };
        let spec = &self.spec;
        slots::render(
            &tddy_fs::DiskFs,
            &spec.agent.spec,
            &SlotInputs {
                workdir: spec.worktree.clone(),
                scratch_dir: spec.session_dir.clone(),
                mcp_server: None,
                allowed_tools: Vec::new(),
                denied_tools: Vec::new(),
                permission_prompt_tool: None,
                preamble: None,
                append_system_prompt_file: None,
                hooks: Some(hooks.params(&spec.agent.spec, &spec.session_id)),
                home: None,
                session_id: Some(spec.session_id.clone()),
            },
        )
        .map_err(|error| format!("the agent's hooks could not be rendered: {error}"))
    }

    /// What the session's exit does once its terminal ends: stop its hook follower and remove its
    /// log, as a daemon target session's exit does.
    fn on_exit(&self, hooks: Option<&SessionHooks>) -> Option<ExitHook> {
        let followers = hooks?.followers();
        let session_id = self.spec.session_id.clone();
        Some(Box::new(move |_capture| {
            Box::pin(async move {
                followers
                    .stop_and_remove_log(&tddy_fs::DiskFs, &session_id)
                    .await
            })
        }))
    }

    async fn launch_with(&self, hooks: Option<&SessionHooks>) -> Result<Arc<PtyHandle>, String> {
        let spec = &self.spec;
        let slots = self.slots(hooks)?;
        let session = HostPtySession {
            manager: &self.manager,
            session_id: &spec.session_id,
            session_type: SESSION_TYPE,
            model: &spec.model,
            env: spec.env.clone(),
            os_user: None,
        };
        if spec.launch_script {
            let shell = spec.shell.as_ref().ok_or_else(|| {
                "--launch-script starts on an ssh or Coder target; a local session has no host launch script".to_string()
            })?;
            return self.launch_through_the_script(shell, &slots).await;
        }
        let handle = match &spec.shell {
            Some(shell) => {
                let launched = launch_on_target(
                    &tddy_fs::DiskFs,
                    &spec.agent,
                    &spec.params,
                    &slots,
                    RemoteLaunch {
                        shell: Arc::clone(shell),
                        worktree: &spec.worktree,
                        session_dir: &spec.session_dir,
                        pointer: None,
                        startup_window: spec.startup_window,
                        start_timeout: spec.start_timeout,
                        clone_root: tddy_agent_launch::remote_agent_launch::clone_root_of_worktree(
                            &spec.worktree,
                            &spec.session_id,
                        ),
                        tmux: false,
                        tmux_location: None,
                    },
                    session,
                    self.on_exit(hooks),
                )
                .await
                .map_err(|error| error.to_string())?;
                launched.handle.resize(spec.rows, spec.cols);
                launched.handle
            }
            None => {
                let handle = launch_host_pty(
                    &tddy_fs::DiskFs,
                    &spec.agent,
                    &spec.params,
                    &slots,
                    &spec.worktree,
                    session,
                    self.on_exit(hooks),
                )
                .await
                .map_err(|error| error.to_string())?;
                handle.resize(spec.rows, spec.cols);
                // The remote launch judges the startup window itself; a local one is judged here,
                // the same way: an agent that ends within it failed to start.
                wait_out_the_startup_window(spec, &handle).await;
                if *handle.pty_done.borrow() {
                    return Err(format!(
                        "the agent exited while starting ({}): {}",
                        exit_description(&handle.task_status()),
                        last_output(&handle)
                    ));
                }
                handle
            }
        };
        Ok(handle)
    }

    /// Start the agent in one call through the target's installed launch script, as a daemon start
    /// does on a host whose roster caches one: the manifest is planned by the daemon's own
    /// [`plan_target_agent`], its expected hash is the installed script's (the driver has no
    /// roster), and the script starts the agent in a tmux session — which the driver then attaches
    /// a terminal to and judges over the startup window, as the many-call launch judges its own.
    async fn launch_through_the_script(
        &self,
        shell: &Arc<dyn RemoteShell>,
        slots: &RenderedSlots,
    ) -> Result<Arc<PtyHandle>, String> {
        let spec = &self.spec;
        let worktree = spec.worktree.to_string_lossy().into_owned();
        let plan = plan_target_agent(
            &tddy_fs::DiskFs,
            &spec.agent,
            &spec.params,
            slots,
            spec.env.clone(),
            &spec.session_dir,
            &spec.worktree,
        )?;
        // No `PATH` of the driver's making: the script builds `<worktree>/.tddy/bin:$HOME/.tddy/bin:
        // <login PATH>` on the target, and a manifest value is exported verbatim (#1267).
        let environment = plan.environment;
        let installed = installed_start_script_sha256(shell.as_ref()).await?;
        let manifest = LaunchManifest {
            session_id: spec.session_id.clone(),
            worktree_path: worktree,
            files: plan.files,
            agent_argv: plan.agent_argv,
            environment,
            expected_script_sha256: installed.clone(),
            worktree_scripts: Vec::new(),
        };
        let result = start_via_launch_script(shell.as_ref(), &manifest, Some(&installed))
            .await
            .map_err(|error| error.to_string())?;
        let location: SharedTmuxLocation = Arc::new(TargetTmux::new(
            spec.session_dir.clone(),
            DRIVER_SUBJECT.to_string(),
            Arc::new(TheTarget {
                shell: Arc::clone(shell),
                worktree: spec.worktree.clone(),
            }),
        ));
        let _ = self.script_run.set(ScriptRun {
            location: Arc::clone(&location),
            tmux_session: result.tmux_session.clone(),
        });
        let handle = self
            .manager
            .attach_terminal_at_location(
                &spec.session_id,
                MAIN_TERMINAL_ID,
                SESSION_TYPE,
                spec.session_dir.clone(),
                location,
                &result.tmux_session,
            )
            .await
            .map_err(|error| {
                format!(
                    "the agent started in tmux session {} but its terminal could not attach: {error:#}",
                    result.tmux_session
                )
            })?;
        handle.resize(spec.rows, spec.cols);
        wait_out_the_startup_window(spec, &handle).await;
        if *handle.pty_done.borrow() {
            return Err(format!(
                "the agent in tmux session {} ended while starting ({}): {}",
                result.tmux_session,
                exit_description(&handle.task_status()),
                last_output(&handle)
            ));
        }
        Ok(handle)
    }

    /// The session's state as `session_status` answers it.
    pub async fn status(&self) -> serde_json::Value {
        match &*self.state.lock().await {
            State::NotStarted => serde_json::json!({ "state": "not_started" }),
            State::Starting => match self.key_prompt.asking() {
                Some(key) => serde_json::json!({
                    "state": "starting",
                    "step": KEY_UNLOCK_STEP,
                    "key": key,
                }),
                None => serde_json::json!({ "state": "starting" }),
            },
            State::Failed(failure) => {
                serde_json::json!({ "state": "exited", "failure": failure })
            }
            State::Started(handle) if *handle.pty_done.borrow() => serde_json::json!({
                "state": "exited",
                "exit": exit_description(&handle.task_status()),
                "last_output": last_output(handle),
            }),
            State::Started(_) => serde_json::json!({ "state": "running" }),
        }
    }

    async fn handle(&self) -> Result<Arc<PtyHandle>, String> {
        match &*self.state.lock().await {
            State::Started(handle) => Ok(Arc::clone(handle)),
            State::NotStarted => {
                Err("the session has not been started: call start_session".to_string())
            }
            State::Starting => Err("the session is still starting".to_string()),
            State::Failed(failure) => Err(format!("the session failed to start: {failure}")),
        }
    }

    /// What the session's terminal shows now.
    pub async fn grid(&self) -> Result<TextGrid, String> {
        let handle = self.handle().await?;
        screen(&handle).ok_or_else(|| "the terminal has not reported its size yet".to_string())
    }

    /// Type `bytes` into the session's terminal, refused once the session has ended.
    pub async fn send(&self, bytes: Vec<u8>) -> Result<(), String> {
        let handle = self.handle().await?;
        if *handle.pty_done.borrow() {
            return Err("the session has exited; nothing was sent".to_string());
        }
        handle.send_input(bytes.into(), 0);
        Ok(())
    }

    /// Wait until the screen holds `text`, with whitespace ignored on both sides — a full-screen
    /// TUI places words by moving the cursor, so the gaps between them are not spaces — or until
    /// `timeout` passes or the session ends.
    pub async fn wait_for(&self, text: &str, timeout: Duration) -> Result<Waited, String> {
        let handle = self.handle().await?;
        let wanted: String = text.split_whitespace().collect();
        let deadline = Instant::now() + timeout;
        loop {
            let grid = screen(&handle);
            let shown: String = grid
                .as_ref()
                .map(|grid| grid.lines.concat())
                .unwrap_or_default()
                .split_whitespace()
                .collect();
            let matched = shown.contains(&wanted);
            let exited = *handle.pty_done.borrow();
            if matched || exited || Instant::now() >= deadline {
                return Ok(Waited {
                    matched,
                    exited,
                    grid,
                });
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Stop the session: its agent on a remote target (by the pid this session's launch recorded
    /// there, whose file the stop removes so no later stop kills whatever reuses the pid), then its
    /// terminal here, waiting for the terminal to end.
    pub async fn stop(&self) -> Result<(), String> {
        let handle = self.handle().await?;
        if let Some(run) = self.script_run.get() {
            // The agent is the tmux session's: ending it ends the agent, and with it the client.
            run.location
                .kill(&run.tmux_session)
                .await
                .map_err(|error| {
                    format!(
                        "the tmux session {} on the target could not be ended: {error}",
                        run.tmux_session
                    )
                })?;
        } else if let Some(shell) = &self.spec.shell {
            let pid_file = self
                .spec
                .worktree
                .join(remote_agent_pid_file(&self.spec.session_id));
            let kill = format!(
                "f='{}'; pid=$(cat \"$f\" 2>/dev/null) && rm -f \"$f\" && kill \"$pid\" 2>/dev/null; true",
                pid_file.to_string_lossy().replace('\'', "'\"'\"'")
            );
            shell.exec(ExecRequest::new(kill)).await.map_err(|error| {
                format!("the agent on the target could not be stopped: {error}")
            })?;
        }
        // Unheld: a stop owns the session's fate, so no detach watcher takes the client over.
        self.manager
            .stop_session_unheld(&self.spec.session_id)
            .await;
        let deadline = Instant::now() + STOP_GRACE;
        while !*handle.pty_done.borrow() {
            if Instant::now() >= deadline {
                return Err(format!(
                    "the session's terminal did not end within {STOP_GRACE:?}"
                ));
            }
            tokio::time::sleep(POLL).await;
        }
        // The session's exit stops its follower and removes its log too, but a stop returns only
        // once both are done: the exit's own removal may still be on its way to the target.
        if let Some(hooks) = self.hooks.get() {
            hooks
                .followers()
                .stop_and_remove_log(&tddy_fs::DiskFs, &self.spec.session_id)
                .await;
            hooks.remove_log(&self.spec.worktree).await;
        }
        Ok(())
    }

    /// The hooks from the `since`-th on.
    pub fn hooks_since(&self, since: usize) -> HooksRead {
        match self.hooks.get() {
            Some(hooks) => {
                let recorder = hooks.recorder();
                HooksRead {
                    followed: true,
                    hooks: recorder.since(since),
                    next: recorder.count(),
                }
            }
            None => HooksRead {
                followed: false,
                hooks: Vec::new(),
                next: 0,
            },
        }
    }

    /// The first hook of `event` from the `since`-th on, waiting up to `timeout`; refused for a
    /// session whose hooks are not followed.
    pub async fn wait_for_hook(
        &self,
        event: &str,
        since: usize,
        timeout: Duration,
    ) -> Result<Option<HookRecord>, String> {
        let hooks = self.hooks.get().ok_or_else(|| {
            "the session's hooks are not followed: it has not started, or its agent declares no hooks"
                .to_string()
        })?;
        Ok(hooks.recorder().wait_for(event, since, timeout).await)
    }
}

/// The SHA-256 of the launch script installed on the target `shell` reaches, hashed there: a pty
/// transport rewrites the newlines of a script read back, so its bytes never arrive as they are.
/// Refused, naming the script, when it is not installed.
async fn installed_start_script_sha256(shell: &dyn RemoteShell) -> Result<String, String> {
    let script = start_script_command();
    let output = shell
        .exec(ExecRequest::new(format!(
            "f={script}; [ -f \"$f\" ] || {{ echo \"no host launch script at $f\" >&2; exit 3; }}; \
             {{ sha256sum \"$f\" 2>/dev/null || shasum -a 256 \"$f\"; }} | cut -d' ' -f1"
        )))
        .await
        .map_err(|error| format!("the host launch script {script} could not be read: {error}"))?;
    // A Coder transport's pty may print its own banner before the hash: the hash is the one
    // 64-hex-digit word.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let hash = stdout
        .split_whitespace()
        .find(|word| word.len() == 64 && word.chars().all(|c| c.is_ascii_hexdigit()));
    let Some(hash) = hash.filter(|_| output.status == 0) else {
        return Err(format!(
            "the host launch script {script} is not installed on the target: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    };
    Ok(hash.to_string())
}

async fn wait_out_the_startup_window(spec: &LaunchSpec, handle: &Arc<PtyHandle>) {
    let deadline = Instant::now() + spec.startup_window;
    while Instant::now() < deadline && !*handle.pty_done.borrow() {
        tokio::time::sleep(POLL.min(spec.startup_window)).await;
    }
}

/// The screen of `handle`'s terminal, once its size is known.
fn screen(handle: &PtyHandle) -> Option<TextGrid> {
    handle.capture.lock().ok()?.text_grid()
}

/// The last non-empty lines `handle`'s terminal showed: its screen, or the raw output when the
/// screen has no size yet.
fn last_output(handle: &PtyHandle) -> String {
    let lines: Vec<String> = match screen(handle) {
        Some(grid) => grid.lines,
        None => handle
            .capture
            .lock()
            .map(|capture| {
                String::from_utf8_lossy(capture.buffered_bytes())
                    .lines()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    };
    let lines: Vec<&str> = lines
        .iter()
        .map(|line| line.trim_end())
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(LAST_OUTPUT_LINES)..].join("\n")
}

/// How the terminal's process ended, in words.
fn exit_description(status: &TaskStatus) -> String {
    match status {
        TaskStatus::Completed {
            exit_code: Some(code),
        } => format!("exit status {code}"),
        TaskStatus::Completed { exit_code: None } => "ended by a signal".to_string(),
        TaskStatus::Failed { message } => format!("failed: {message}"),
        TaskStatus::Cancelled => "stopped".to_string(),
        TaskStatus::Pending | TaskStatus::Running => "ended".to_string(),
    }
}
