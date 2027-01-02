//! Unit tests: the split agent's PTY starts from the allow-listed environment (`#agent-tools 28/28`).
//!
//! The daemon's environment is this test process's. The main-terminal port is a double that keeps
//! what it is asked to spawn.

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code.
#![cfg(test)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_cli_sessions_api::api::{MainTerminals, RenderedMain, SessionTerminal};
use tddy_task_api::api::TaskStatus;
use tddy_task_terminal::TerminalCapture;
use tokio::sync::watch;

use crate::svc_spawn_split_agent::split_agent_pty::spawn_split_agent_pty;
use crate::svc_spawn_split_agent::split_agent_pty::SplitAgentPty;

const SESSION_MARKER: &str = "CLAUDE_CODE_CHILD_SESSION";
const INHERITED_TDDY: &str = "TDDY_ALLOW_LIST_PROBE";
/// A provider key the daemon holds that the `claude` spec does not declare.
const UNDECLARED_KEY: &str = "OTHER_VENDOR_API_KEY";

fn a_daemon_holding_a_marker_tddy_config_and_an_undeclared_key() {
    static PLANTED: std::sync::Once = std::sync::Once::new();
    PLANTED.call_once(|| {
        std::env::set_var(SESSION_MARKER, "1");
        std::env::set_var(INHERITED_TDDY, "/etc/tddy/probe");
        std::env::set_var(UNDECLARED_KEY, "sk-other");
    });
}

/// Main terminals that keep each main they are asked to spawn and start nothing.
#[derive(Default)]
struct KeptMains(Mutex<Vec<RenderedMain>>);

impl KeptMains {
    /// The environment the one spawned main was given.
    fn environment(&self) -> BTreeMap<String, String> {
        let mains = self.0.lock().expect("the kept mains are not poisoned");
        let [main] = mains.as_slice() else {
            panic!("expected one main to be spawned, got {}", mains.len());
        };
        main.env.iter().cloned().collect()
    }
}

#[async_trait]
impl MainTerminals for KeptMains {
    async fn spawn_main(
        &self,
        _session_id: &str,
        main: RenderedMain,
    ) -> anyhow::Result<Arc<dyn SessionTerminal>> {
        self.0
            .lock()
            .expect("the kept mains are not poisoned")
            .push(main);
        Ok(Arc::new(AnUnwatchedTerminal))
    }

    async fn record_main(&self, _session_id: &str, _tddy_data_dir: &Path) {
        panic!("spawning the split agent's PTY records nothing");
    }
}

/// The terminal of a main no test watches: every question fails the test.
struct AnUnwatchedTerminal;

impl SessionTerminal for AnUnwatchedTerminal {
    fn pid(&self) -> u32 {
        panic!("spawning the split agent's PTY reads no pid")
    }

    fn ended(&self) -> watch::Receiver<bool> {
        panic!("spawning the split agent's PTY watches no end")
    }

    fn task_status(&self) -> TaskStatus {
        panic!("spawning the split agent's PTY reads no status")
    }

    fn capture(&self) -> Arc<Mutex<TerminalCapture>> {
        panic!("spawning the split agent's PTY reads no capture")
    }
}

#[tokio::test]
async fn the_split_agents_pty_sees_no_unlisted_daemon_variable() {
    // Given — the split agent's spec, and a daemon holding what no agent may see
    a_daemon_holding_a_marker_tddy_config_and_an_undeclared_key();
    let spec = tddy_coding_agent_specs::embedded_spec("claude").expect("claude is built in");
    let context_dir = tempfile::tempdir().expect("context dir");
    let session_dir = tempfile::tempdir().expect("session dir");
    let terminals = KeptMains::default();

    // When
    let _handle = spawn_split_agent_pty(
        &terminals,
        &spec,
        &tddy_coding_agent_specs::AgentEnvBase::builtin(),
        SplitAgentPty {
            session_id: "019d105b-ac0f-78d3-9a89-409731145a60",
            session_type: "claude-cli",
            context_dir: context_dir.path().to_path_buf(),
            session_tools_bin_dir: session_dir.path().join("bin"),
            model: "opus",
            argv: vec!["claude".to_string()],
            prompt: None,
            flags: Vec::new(),
            os_user: None,
            on_exit: None,
        },
    )
    .await
    .expect("the split agent is spawned");
    let env = terminals.environment();

    // Then
    for dropped in [SESSION_MARKER, INHERITED_TDDY, UNDECLARED_KEY] {
        assert!(
            !env.contains_key(dropped),
            "{dropped} reached the split agent: {:?}",
            env.keys().collect::<Vec<_>>()
        );
    }
    assert!(env.contains_key("PATH"), "PATH is a base variable");
    let bin_prefix = format!("{}:", session_dir.path().join("bin").display());
    assert!(
        env.get("PATH")
            .is_some_and(|path| path.starts_with(&bin_prefix)),
        "the session tools bin is first on the split agent's PATH: {:?}",
        env.get("PATH")
    );
}

#[tokio::test]
async fn the_split_agents_pty_carries_its_specs_launch_variables() {
    // Given — the split agent's spec, whose run section asks for the fullscreen renderer
    let spec = tddy_coding_agent_specs::embedded_spec("claude").expect("claude is built in");
    let context_dir = tempfile::tempdir().expect("context dir");
    let session_dir = tempfile::tempdir().expect("session dir");
    let terminals = KeptMains::default();

    // When the split agent is spawned
    let _handle = spawn_split_agent_pty(
        &terminals,
        &spec,
        &tddy_coding_agent_specs::AgentEnvBase::builtin(),
        SplitAgentPty {
            session_id: "019d105b-ac0f-78d3-9a89-409731145a61",
            session_type: "claude-cli",
            context_dir: context_dir.path().to_path_buf(),
            session_tools_bin_dir: session_dir.path().join("bin"),
            model: "opus",
            argv: vec!["claude".to_string()],
            prompt: None,
            flags: Vec::new(),
            os_user: None,
            on_exit: None,
        },
    )
    .await
    .expect("the split agent is spawned");
    let env = terminals.environment();

    // Then it runs with the spec's own launch variables, as a co-located agent does
    assert_eq!(
        env.get("CLAUDE_CODE_NO_FLICKER").map(String::as_str),
        Some("1"),
        "the split agent must get the spec's run.env"
    );
}
