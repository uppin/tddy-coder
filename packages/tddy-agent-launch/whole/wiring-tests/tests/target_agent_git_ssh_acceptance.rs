//! Acceptance: a target session's agent loses its git key mid-session, and its git waits for the
//! session's owner to unlock it on the target instead of failing (`#key-unlock` 7/7).
//!
//! The target is this machine through a throwaway login: real `ssh-keygen` keys and a real
//! `ssh-agent`, with only `ssh -G` stood in. The owner is a scripted stand-in.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-target-git-key-prd.md

mod target_login_support;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::target_ssh_key::TargetSshKeyHandler;
use tddy_core::toolcall::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
use tddy_remote_shell::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, InteractiveCommand, RemoteShell,
    RemoteShellError, ShellAddress, StreamedExec,
};
use tddy_ssh_key::{
    AskpassOutcome, KeyLifetime, KeyLoading, KeyOperation, KeySite, OperatorPassphrase, Passphrase,
    PassphraseRequest, PromptContext, PromptWait,
};

use target_login_support::{a_target_login, ALoginShell, ATargetLogin, Passphrase as KeyPass};

const THE_PASSPHRASE: &str = "correct horse";
const SESSION: &str = "01900000-0000-7000-8000-AABB00000A01";

/// The target's shell, recording every command line, and forwarding the operator's agent when
/// told to.
struct TheTarget {
    login: ALoginShell,
    forwarding: AgentForwarding,
    seen: Mutex<Vec<String>>,
}

impl TheTarget {
    fn of(login: &ATargetLogin, forwarding: AgentForwarding) -> Arc<Self> {
        Arc::new(Self {
            login: login.shell(),
            forwarding,
            seen: Mutex::new(Vec::new()),
        })
    }

    fn note(&self, command: &str) {
        self.seen.lock().unwrap().push(command.to_string());
    }

    fn commands_run(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl RemoteShell for TheTarget {
    fn address(&self) -> ShellAddress {
        self.login.address()
    }

    fn agent_forwarding(&self) -> AgentForwarding {
        self.forwarding
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.note(&request.command);
        self.login.exec(request).await
    }

    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        self.note(&request.command);
        self.login.exec_observed(request, observer).await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.note(command);
        self.login.exec_streamed(command).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.login.interactive(command)
    }
}

/// The owner, answering every prompt with `answer` and recording what it was asked.
struct AnOwner {
    answer: Option<&'static str>,
    asked: Mutex<Vec<(String, PromptWait, PromptContext)>>,
}

impl AnOwner {
    fn answering(answer: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn asked(&self) -> Vec<(String, PromptWait, PromptContext)> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl OperatorPassphrase for AnOwner {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        self.asked.lock().unwrap().push((
            request.operator.to_string(),
            request.wait,
            request.context.clone(),
        ));
        match self.answer {
            Some(answer) => AskpassOutcome::Answer(Passphrase::from_plaintext(answer.into())),
            None => AskpassOutcome::Refused("cancelled by the operator".to_string()),
        }
    }
}

/// A target whose git key has [`THE_PASSPHRASE`] and has left the target's agent.
fn a_target_whose_agent_lost_the_key() -> ATargetLogin {
    a_target_login()
        .with_key("id_ed25519", KeyPass::Is(THE_PASSPHRASE))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent()
}

fn the_handler(target: Arc<TheTarget>, owner: Arc<AnOwner>) -> TargetSshKeyHandler {
    TargetSshKeyHandler {
        key_settler: Arc::new(tddy_ssh_key::SshKeyLoader),
        owner: "ada".to_string(),
        session_id: SESSION.to_string(),
        target_shell: target,
        asker: owner,
        loading: KeyLoading {
            lifetime: KeyLifetime::default(),
            site: KeySite::Target,
        },
    }
}

/// What the target agent's wrapper sends for a push to GitHub.
fn a_push_to_github() -> SshKeyRequest {
    SshKeyRequest {
        host: "github.com".to_string(),
        options: vec!["-o".to_string(), "SendEnv=GIT_PROTOCOL".to_string()],
    }
}

/// Whether the target's agent holds its key `name`.
fn the_agent_holds(login: &ATargetLogin, name: &str) -> bool {
    let run = |args: &[&str], sock: Option<String>| {
        let mut command = std::process::Command::new(args[0]);
        command.args(&args[1..]);
        if let Some(sock) = sock {
            command.env("SSH_AUTH_SOCK", sock);
        }
        String::from_utf8_lossy(&command.output().expect("runs").stdout).into_owned()
    };
    let public = format!("{}.pub", login.key_path(name));
    let key = run(&["ssh-keygen", "-l", "-E", "sha256", "-f", &public], None);
    let held = run(
        &["ssh-add", "-l", "-E", "sha256"],
        Some(login.agent_socket()),
    );
    key.split_whitespace()
        .nth(1)
        .is_some_and(|fingerprint| held.contains(fingerprint))
}

#[tokio::test]
async fn a_target_agents_push_with_the_key_gone_asks_the_owner_and_loads_it_on_the_target() {
    // Given a running target session whose git key has left the target's agent
    let login = a_target_whose_agent_lost_the_key();
    let target = TheTarget::of(&login, AgentForwarding::Off);
    let owner = AnOwner::answering(Some(THE_PASSPHRASE));

    // When the agent's push asks for the key
    let answered = the_handler(target.clone(), owner.clone())
        .ssh_key(a_push_to_github())
        .await;

    // Then the owner was asked once, mid-session, about this session's agent git; the key is back
    // in the target's agent, loaded for the default lifetime; and the push may go ahead
    assert_eq!(answered, SshKeyResponse::ready());
    assert_eq!(
        owner.asked(),
        vec![(
            "ada".to_string(),
            PromptWait::MidSession,
            PromptContext {
                session_id: Some(SESSION.to_string()),
                operation: KeyOperation::AgentGit,
            },
        )]
    );
    assert!(the_agent_holds(&login, "id_ed25519"));
    assert!(
        target
            .commands_run()
            .iter()
            .any(|command| command.contains("ssh-add -t 28800 ")),
        "{:?}",
        target.commands_run()
    );
}

#[tokio::test]
async fn a_forwarded_agent_session_never_asks() {
    // Given a target session that forwards the operator's agent
    let login = a_target_whose_agent_lost_the_key();
    let target = TheTarget::of(&login, AgentForwarding::On);
    let owner = AnOwner::answering(Some(THE_PASSPHRASE));

    // When its agent's git asks for the key
    let answered = the_handler(target.clone(), owner.clone())
        .ssh_key(a_push_to_github())
        .await;

    // Then ssh may run on the forwarded agent, and nothing ran on the target
    assert_eq!(answered, SshKeyResponse::ready());
    assert_eq!(owner.asked(), Vec::new());
    assert_eq!(target.commands_run(), Vec::<String>::new());
}

#[tokio::test]
async fn a_cancelled_prompt_fails_the_target_agents_git_at_once() {
    // Given an owner who cancels
    let login = a_target_whose_agent_lost_the_key();
    let target = TheTarget::of(&login, AgentForwarding::Off);
    let owner = AnOwner::answering(None);

    // When the agent's git asks for the key
    let answered = the_handler(target, owner).ssh_key(a_push_to_github()).await;

    // Then it is told the prompt was cancelled, and nothing was loaded
    assert_eq!(answered, SshKeyResponse::Cancelled);
    assert!(!the_agent_holds(&login, "id_ed25519"));
}

#[test]
fn the_target_agent_environment_routes_git_ssh_through_the_wrapper() {
    // Given the git environment a target session's agent is launched with
    let identity = tddy_accounts_records::GitIdentity {
        name: "Ada".to_string(),
        email: "ada@example.com".to_string(),
    };
    let env = tddy_agent_launch::session_git::session_git_environment_of(&identity);

    // When the target agent's command is composed
    let command = tddy_agent_launch::remote_agent_launch::remote_agent_command(
        std::path::Path::new("/home/ada/work/alpha"),
        SESSION,
        &["claude".to_string()],
        &env,
    );

    // Then git's ssh on the target is the wrapper, which `tddy-tools` provides there
    let wrapper = tddy_agent_launch::session_ssh_key::AGENT_GIT_SSH_COMMAND;
    assert!(
        command.contains("GIT_SSH_COMMAND=") && command.contains(wrapper),
        "{command}"
    );
}
