use crate::test_util::TestDaemon;
use std::path::PathBuf;
use tddy_fs_contract::Fs as _;

impl TestDaemon {
    /// Make `session_id` live as the daemon defines it: hold a main agent terminal for it. The
    /// agent is a stub that records the first `INT` or `TERM` it receives, then exits; it is ready
    /// (its traps installed) when this returns. A `pid` recorded in `.session.yaml` makes a
    /// session active no longer; this does.
    pub async fn holds_a_main_agent(&self, session_id: &str) -> HeldMain {
        self.holds_a_main_agent_that(session_id, StandInTemperament::HonoursSigterm)
            .await
    }

    /// [`Self::holds_a_main_agent`], whose stub behaves as `temperament` says on SIGTERM
    /// (`#hard-stop` 1/5): one that ignores it stands in for the frozen agent of 2026-12-06.
    pub async fn holds_a_main_agent_that(
        &self,
        session_id: &str,
        temperament: StandInTemperament,
    ) -> HeldMain {
        let dir = tempfile::tempdir().expect("a directory for the stub agent");
        let record = dir.path().join("signal-received");
        let ready = dir.path().join("ready");
        let script = dir.path().join("agent.sh");
        let child_pid = dir.path().join("child-pid");
        let release = dir.path().join("release");
        let finished = dir.path().join("finished");
        let prelude = temperament.prelude(&record, &child_pid, &release, &finished, &ready);
        // `DiskFs`: a fixture helper, not production code — but the port guard reads this file
        // textually, and the stub script must be a real executable file either way.
        self.inner.fs.write(
            &script,
            format!(
                "#!/bin/sh\n{prelude}trap 'echo INT > \"{r}\"; exit 0' INT\ntouch \"{ready}\"\nwhile :; do sleep 0.05; done\n",
                r = record.display(),
                ready = ready.display()
            )
            .as_bytes(),
        )
        .expect("write the stub agent");
        self.inner
            .fs
            .set_mode(&script, 0o755)
            .expect("make the stub agent executable");
        let pid = self
            .inner
            .terminal_manager()
            .start_with_options(
                session_id,
                std::env::temp_dir(),
                "test-model",
                vec![script.to_string_lossy().to_string()],
                "claude-cli",
                None,
                None,
                Vec::new(),
                Vec::new(),
                None,
            )
            .await
            .expect("a main agent terminal starts")
            .pid;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !ready.exists() {
            assert!(
                std::time::Instant::now() < deadline,
                "the stub agent never installed its traps"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        HeldMain {
            pid,
            fs: std::sync::Arc::clone(&self.inner.fs),
            record,
            child_pid,
            release,
            finished,
            _dir: dir,
        }
    }

    /// Whether the daemon still serves `session_id`'s main terminal.
    pub async fn serves_a_main_for(&self, session_id: &str) -> bool {
        self.inner
            .terminal_manager()
            .get(session_id)
            .await
            .is_some()
    }

    /// Stop everything the daemon holds for `session_id`: the session is no longer live.
    pub async fn stops_holding(&self, session_id: &str) {
        self.inner.terminal_manager().stop_session(session_id).await;
    }
}

/// A main agent a [`TestDaemon`] holds for a session ([`TestDaemon::holds_a_main_agent`]).
pub struct HeldMain {
    /// The agent's process id: where a signal to its session lands.
    pub pid: u32,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    record: PathBuf,
    child_pid: PathBuf,
    release: PathBuf,
    finished: PathBuf,
    _dir: tempfile::TempDir,
}

impl HeldMain {
    /// The signal (`INT` or `TERM`) the agent received, waiting up to ten seconds for it.
    pub async fn signal_received(&self) -> Option<String> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if let Ok(text) = self.fs.read_to_string(&self.record) {
                // The trap creates the record before the shell writes the signal into it; an
                // empty read is a write still in flight, not an agent that received nothing.
                let text = text.trim().to_string();
                if !text.is_empty() {
                    return Some(text);
                }
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }
}

/// Open a conversation of `session_id` with `agent_id` whose turn loop runs on
/// `daemon_instance_id`, as the subagent route records a forwarded open — so a test can see what a
/// close or a delete of the session does with it.
pub async fn open_a_remote_conversation(
    host: &crate::connection_service::DaemonSessionHost,
    conversation_id: &str,
    session_id: &str,
    agent_id: &str,
    daemon_instance_id: &str,
) {
    host.open_agent_conversations()
        .insert(
            conversation_id.to_string(),
            tddy_session_agents::AgentConversation::Remote {
                session_id: session_id.to_string(),
                agent_id: agent_id.to_string(),
                daemon_instance_id: daemon_instance_id.to_string(),
            },
        )
        .await;
}

/// Whether `conversation_id` is still open on `host`.
pub async fn conversation_is_open(
    host: &crate::connection_service::DaemonSessionHost,
    conversation_id: &str,
) -> bool {
    host.open_agent_conversations()
        .contains(conversation_id)
        .await
}

/// How a [`HeldMain`]'s stub answers SIGTERM (`#hard-stop` 1/5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandInTemperament {
    /// Records `TERM` and exits.
    HonoursSigterm,
    /// Ignores SIGTERM: only SIGKILL ends it, as the frozen cursor-agent of 2026-12-06.
    IgnoresSigterm,
    /// Ignores SIGTERM, and runs a child in its own process group that ignores it too — so only a
    /// SIGKILL of the group ends the child.
    IgnoresSigtermWithAChildInItsGroup,
    /// Records `TERM`, then holds in its SIGTERM handler until the test releases it
    /// ([`HeldMain::release_its_sigterm_handler`]), then records that it finished and exits 0
    /// (`#hard-stop` 3/5): an agent saving its work as it is stopped, which an instant SIGKILL
    /// would cut off.
    FinishesItsSigtermHandlerWhenReleased,
    /// Reports ready, then blocks reading its terminal: it writes nothing, uses no CPU and keeps
    /// every signal's default action, so any signal ends it (`#hard-stop` 4/5) — a frozen agent as
    /// the freeze watchdog sees it.
    SitsSilent,
}

impl StandInTemperament {
    /// The stub's lines before it reports ready.
    fn prelude(
        self,
        record: &std::path::Path,
        child_pid: &std::path::Path,
        release: &std::path::Path,
        finished: &std::path::Path,
        ready: &std::path::Path,
    ) -> String {
        match self {
            Self::HonoursSigterm => format!(
                "trap 'echo TERM > \"{r}\"; exit 0' TERM\n",
                r = record.display()
            ),
            Self::IgnoresSigterm => "trap '' TERM\n".to_string(),
            // An ignored signal stays ignored in the child the stub starts.
            Self::IgnoresSigtermWithAChildInItsGroup => format!(
                "trap '' TERM\n(while :; do sleep 0.05; done) &\necho $! > \"{c}\"\n",
                c = child_pid.display()
            ),
            Self::FinishesItsSigtermHandlerWhenReleased => format!(
                "trap 'echo TERM > \"{r}\"; while [ ! -e \"{rel}\" ]; do sleep 0.05; done; echo FINISHED > \"{fin}\"; exit 0' TERM\n",
                r = record.display(),
                rel = release.display(),
                fin = finished.display()
            ),
            Self::SitsSilent => format!(
                "touch \"{ready}\"\nexec cat > /dev/null\n",
                ready = ready.display()
            ),
        }
    }
}

impl HeldMain {
    /// Let a [`StandInTemperament::FinishesItsSigtermHandlerWhenReleased`] stub's SIGTERM handler
    /// finish.
    pub fn release_its_sigterm_handler(&self) {
        self.fs
            .write(&self.release, b"")
            .expect("release the stub's SIGTERM handler");
    }

    /// Whether the stub's SIGTERM handler ran to its end.
    pub fn finished_its_sigterm_handler(&self) -> bool {
        self.fs
            .read_to_string(&self.finished)
            .is_ok_and(|text| text.trim() == "FINISHED")
    }

    /// Whether the agent's process still exists.
    pub fn is_running(&self) -> bool {
        process_exists(self.pid)
    }

    /// Whether the child the stub started in its group still exists — `false` when it started
    /// none.
    pub fn group_child_is_running(&self) -> bool {
        self.fs
            .read_to_string(&self.child_pid)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
            .is_some_and(process_exists)
    }
}

/// Whether `pid` names a process that is not a zombie.
fn process_exists(pid: u32) -> bool {
    tddy_cli_sessions::process_start::live_process_start(pid).is_some()
}
