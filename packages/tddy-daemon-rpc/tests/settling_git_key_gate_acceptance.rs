//! The daemon's key gate settles a key as the operation's OS user with n1's loader: it asks the
//! caller with the operation and wait it names, or — with nobody to ask — fails naming the key and
//! the fix, raising no prompt (`#key-unlock` 5/7).
//!
//! Real `ssh-keygen` keys and a real `ssh-agent` for the current user; the destination names its
//! key on the command line (`-F /dev/null -i <key>`), as `daemon.yaml`'s `git.ssh_command` would,
//! so the user's own ssh config is never read. The operator is a scripted stand-in.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-daemon-git-key-prd.md

use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_daemon_rpc::git_key_gate::SettlingGitKeyGate;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key::{
    AskpassOutcome, KeyLifetime, KeyLoading, KeyOperation, KeySite, OperatorPassphrase, Passphrase,
    PassphraseRequest, PromptContext, PromptWait, SshDestination,
};
use tddy_worktree_service::git_key_gate::{GitKeyGate, KeyAsking};

const THE_PASSPHRASE: &str = "correct horse";
const SESSION: &str = "01900000-0000-7000-8000-AABB00000701";

/// A locked key and an agent of the current user's, under one short directory (a Unix socket path
/// is limited to about 104 bytes). The agent is stopped by its own pid.
struct AKeyAndAnAgent {
    dir: tempfile::TempDir,
    agent: Child,
}

fn a_locked_key_and_an_empty_agent() -> AKeyAndAnAgent {
    let dir = tempfile::Builder::new()
        .prefix("kg")
        .tempdir_in("/tmp")
        .unwrap();
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", THE_PASSPHRASE, "-f"])
        .arg(dir.path().join("id_ed25519"))
        .status()
        .expect("ssh-keygen runs");
    assert!(made.success());
    let mut agent = Command::new("ssh-agent")
        .args(["-D", "-a"])
        .arg(dir.path().join("agent.sock"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("ssh-agent runs");
    // The agent prints its environment once it listens: that line is the readiness signal.
    let mut ready = String::new();
    BufReader::new(agent.stdout.take().expect("the agent's stdout"))
        .read_line(&mut ready)
        .expect("the agent says where it listens");
    AKeyAndAnAgent { dir, agent }
}

impl AKeyAndAnAgent {
    fn key(&self) -> PathBuf {
        self.dir.path().join("id_ed25519")
    }

    fn socket(&self) -> PathBuf {
        self.dir.path().join("agent.sock")
    }

    /// The destination as the operation's ssh is given it: this key, and no user config.
    fn destination(&self) -> SshDestination {
        SshDestination::to("git.example.com").with_options([
            "-F".to_string(),
            "/dev/null".to_string(),
            "-i".to_string(),
            self.key().display().to_string(),
            "-o".to_string(),
            "IdentitiesOnly=yes".to_string(),
        ])
    }

    fn holds_the_key(&self) -> bool {
        let listed = Command::new("ssh-add")
            .arg("-l")
            .env("SSH_AUTH_SOCK", self.socket())
            .output()
            .expect("ssh-add runs");
        listed.status.success() && !listed.stdout.is_empty()
    }

    fn gate(&self, asker: Arc<dyn OperatorPassphrase>) -> SettlingGitKeyGate {
        let socket = self.socket();
        SettlingGitKeyGate {
            fs: std::sync::Arc::new(tddy_fs_testing::DiskFs),
            backend: SpawnBackendChoice::ForkedWorker,
            agent_socket_for: Arc::new(move |_os_user: &str| Ok(Some(socket.clone()))),
            asker,
            loading: KeyLoading {
                lifetime: KeyLifetime::default(),
                site: KeySite::DaemonHost {
                    askpass: tddy_workspace_bins::built_workspace_bin("tddy-askpass"),
                },
            },
        }
    }
}

impl Drop for AKeyAndAnAgent {
    fn drop(&mut self) {
        let _ = self.agent.kill();
        let _ = self.agent.wait();
    }
}

/// An operator who knows the passphrase, recording what they were asked.
#[derive(Default)]
struct AnOperator {
    asked: Mutex<Vec<(String, PromptWait, PromptContext)>>,
}

#[async_trait]
impl OperatorPassphrase for AnOperator {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        self.asked.lock().unwrap().push((
            request.operator.to_string(),
            request.wait,
            request.context.clone(),
        ));
        AskpassOutcome::Answer(Passphrase::from_plaintext(THE_PASSPHRASE.into()))
    }
}

fn current_os_user() -> String {
    std::env::var("USER").expect("USER is set")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_with_nobody_to_ask_fails_naming_the_key_and_raises_no_prompt() {
    // Given a locked key the user's agent does not hold
    let world = a_locked_key_and_an_empty_agent();
    let operator = Arc::new(AnOperator::default());
    let gate = world.gate(operator.clone());

    // When a fetch nobody started settles it
    let refused = gate
        .settle(&current_os_user(), &world.destination(), KeyAsking::Nobody)
        .await
        .expect_err("nobody can unlock it");

    // Then it is refused naming the key — never a manual `ssh-add` (n125) — and nobody was asked
    assert!(
        refused.contains(&world.key().display().to_string()) && !refused.contains("ssh-add"),
        "{refused}"
    );
    assert_eq!(operator.asked.lock().unwrap().len(), 0);
    assert!(!world.holds_the_key());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_is_asked_with_the_operation_and_wait_and_the_key_is_loaded() {
    // Given a locked key, and the operator who pushed
    let world = a_locked_key_and_an_empty_agent();
    let operator = Arc::new(AnOperator::default());
    let gate = world.gate(operator.clone());

    // When the push settles it
    gate.settle(
        &current_os_user(),
        &world.destination(),
        KeyAsking::Caller {
            operator: "ada".to_string(),
            session_id: Some(SESSION.to_string()),
            operation: KeyOperation::Push,
            wait: PromptWait::MidSession,
        },
    )
    .await
    .unwrap_or_else(|refused| panic!("the key is loaded: {refused}"));

    // Then ada was asked once, mid-session, about this session's push, and the agent holds the key
    assert_eq!(
        *operator.asked.lock().unwrap(),
        vec![(
            "ada".to_string(),
            PromptWait::MidSession,
            PromptContext {
                session_id: Some(SESSION.to_string()),
                operation: KeyOperation::Push,
            },
        )]
    );
    assert!(world.holds_the_key());
    let _: &Path = world.dir.path();
}
