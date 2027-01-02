//! Acceptance: the key the daemon host dials a plain-ssh target with is settled before the dial,
//! asking the session's owner for a locked one (`#key-unlock` 6/7).
//!
//! The daemon host is a throwaway login on this machine: real `ssh-keygen` keys and a real
//! `ssh-agent`, with only `ssh -G` stood in, because OpenSSH reads `~/.ssh/config` from the passwd
//! home and the real one would answer with the test runner's own config. The host shell hands its
//! commands that agent, as `OsUserShell::with_agent_socket` does, and records them.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-target-connection-key-prd.md

mod target_login_support;

use std::sync::Mutex;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::target_connection_key::{connection_destination, settle_the_connection_key};
use tddy_remote_shell::{
    ExecObserver, ExecOutput, ExecRequest, InteractiveCommand, RemoteShell, RemoteShellError,
    ShellAddress, SshShell, StreamedExec,
};
use tddy_rpc::Code;
use tddy_ssh_key::{
    AskpassOutcome, KeyLifetime, KeyLoading, KeyOperation, KeyPrompting, KeySite,
    OperatorPassphrase, Passphrase, PassphraseRequest, PromptContext, PromptWait, SshDestination,
};

use target_login_support::{a_target_login, ALoginShell, ATargetLogin, Passphrase as KeyPass};

/// The alias the target is dialled by.
const THE_ALIAS: &str = "build-box";
const THE_PASSPHRASE: &str = "correct horse";
const SESSION: &str = "01900000-0000-7000-8000-AABB00000801";

/// The daemon host as the session's OS user: the login's shell, every command run with the login's
/// agent as `SSH_AUTH_SOCK`, every command line recorded.
struct TheDaemonHost {
    login: ALoginShell,
    agent: String,
    seen: Mutex<Vec<String>>,
}

impl TheDaemonHost {
    fn of(login: &ATargetLogin) -> Self {
        Self {
            login: login.shell(),
            agent: login.agent_socket(),
            seen: Mutex::new(Vec::new()),
        }
    }

    fn with_the_agent(&self, command: &str) -> String {
        self.seen.lock().unwrap().push(command.to_string());
        format!(
            "SSH_AUTH_SOCK='{}'; export SSH_AUTH_SOCK; {command}",
            self.agent
        )
    }

    fn commands_run(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl RemoteShell for TheDaemonHost {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("os-user", "ada")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        let command = self.with_the_agent(&request.command);
        self.login.exec(ExecRequest { command, ..request }).await
    }

    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        let command = self.with_the_agent(&request.command);
        self.login
            .exec_observed(ExecRequest { command, ..request }, observer)
            .await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        let command = self.with_the_agent(command);
        self.login.exec_streamed(&command).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.login.interactive(command)
    }
}

/// A daemon host whose connection key `id_ed25519` has [`THE_PASSPHRASE`], with an agent that does
/// not hold it yet.
fn a_host_whose_agent_lacks_the_connection_key() -> ATargetLogin {
    a_target_login()
        .with_key("id_ed25519", KeyPass::Is(THE_PASSPHRASE))
        .whose_ssh_config_names(&["~/.ssh/id_ed25519"])
        .running_an_agent()
}

/// The owner, answering every prompt with [`THE_PASSPHRASE`] and recording what it was asked.
#[derive(Default)]
struct AnOwner {
    asked: Mutex<Vec<(String, PromptWait, PromptContext)>>,
}

#[async_trait]
impl OperatorPassphrase for AnOwner {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        self.asked.lock().unwrap().push((
            request.operator.to_string(),
            request.wait,
            request.context.clone(),
        ));
        AskpassOutcome::Answer(Passphrase::from_plaintext(THE_PASSPHRASE.into()))
    }
}

impl AnOwner {
    fn asked(&self) -> Vec<(String, PromptWait, PromptContext)> {
        self.asked.lock().unwrap().clone()
    }
}

fn asking(owner: &AnOwner, wait: PromptWait) -> KeyPrompting<'_> {
    KeyPrompting::AskOperator {
        operator: "ada",
        asker: owner,
        wait,
        context: PromptContext {
            session_id: Some(SESSION.to_string()),
            operation: KeyOperation::TargetConnection,
        },
    }
}

fn loading_on_the_daemon_host() -> KeyLoading {
    KeyLoading {
        lifetime: KeyLifetime::default(),
        site: KeySite::DaemonHost {
            askpass: tddy_workspace_bins::built_workspace_bin("tddy-askpass"),
        },
    }
}

/// Whether the login's agent holds its key `name`.
fn the_agent_holds(login: &ATargetLogin, name: &str) -> bool {
    let fingerprint = |args: &[&str], sock: Option<&str>| {
        let mut command = std::process::Command::new(args[0]);
        command.args(&args[1..]);
        if let Some(sock) = sock {
            command.env("SSH_AUTH_SOCK", sock);
        }
        String::from_utf8_lossy(&command.output().expect("runs").stdout).into_owned()
    };
    let public = format!("{}.pub", login.key_path(name));
    let key = fingerprint(&["ssh-keygen", "-l", "-E", "sha256", "-f", &public], None);
    let held = fingerprint(
        &["ssh-add", "-l", "-E", "sha256"],
        Some(&login.agent_socket()),
    );
    key.split_whitespace()
        .nth(1)
        .is_some_and(|fingerprint| held.contains(fingerprint))
}

#[test]
fn the_connection_destination_is_the_alias_with_the_options_every_dial_carries() {
    assert_eq!(
        connection_destination(&SshShell::new(THE_ALIAS)),
        SshDestination::to(THE_ALIAS).with_options(SshShell::ssh_options())
    );
}

#[tokio::test]
async fn a_form_start_with_a_locked_connection_key_asks_the_owner_and_loads_it_on_the_daemon_host()
{
    // Given a daemon host whose agent lacks the locked key the target is dialled with
    let login = a_host_whose_agent_lacks_the_connection_key();
    let host = TheDaemonHost::of(&login);
    let owner = AnOwner::default();

    // When a form start settles the connection key before dialling
    settle_the_connection_key(
        &tddy_ssh_key::SshKeyLoader,
        &host,
        &SshShell::new(THE_ALIAS),
        asking(&owner, PromptWait::AtStart),
        &loading_on_the_daemon_host(),
    )
    .await
    .unwrap_or_else(|status| panic!("the key is loaded: {}", status.message()));

    // Then the owner was asked once, at the start wait, about this session's connection; the key is
    // in the daemon host's agent; and the check looked at the alias the shell dials
    assert_eq!(
        owner.asked(),
        vec![(
            "ada".to_string(),
            PromptWait::AtStart,
            PromptContext {
                session_id: Some(SESSION.to_string()),
                operation: KeyOperation::TargetConnection,
            },
        )]
    );
    assert!(the_agent_holds(&login, "id_ed25519"));
    assert!(
        host.commands_run()
            .iter()
            .any(|command| command.contains(" -G") && command.contains(THE_ALIAS)),
        "{:?}",
        host.commands_run()
    );
}

#[tokio::test]
async fn a_reconnect_asks_with_the_mid_session_wait() {
    // Given the same locked connection key, and a running session reconnecting
    let login = a_host_whose_agent_lacks_the_connection_key();
    let host = TheDaemonHost::of(&login);
    let owner = AnOwner::default();

    // When the reconnect settles it
    settle_the_connection_key(
        &tddy_ssh_key::SshKeyLoader,
        &host,
        &SshShell::new(THE_ALIAS),
        asking(&owner, PromptWait::MidSession),
        &loading_on_the_daemon_host(),
    )
    .await
    .unwrap_or_else(|status| panic!("the key is loaded: {}", status.message()));

    // Then the owner had the mid-session ten minutes
    let waits: Vec<PromptWait> = owner.asked().into_iter().map(|(_, w, _)| w).collect();
    assert_eq!(waits, vec![PromptWait::MidSession]);
}

#[tokio::test]
async fn an_agent_tool_start_fails_fast_naming_the_connection_key_the_alias_and_the_fix() {
    // Given a locked connection key and a start nobody can answer for
    let login = a_host_whose_agent_lacks_the_connection_key();
    let host = TheDaemonHost::of(&login);

    // When it settles the connection key
    let refused = settle_the_connection_key(
        &tddy_ssh_key::SshKeyLoader,
        &host,
        &SshShell::new(THE_ALIAS),
        KeyPrompting::FailFast,
        &loading_on_the_daemon_host(),
    )
    .await
    .expect_err("a locked key with nobody to ask");

    // Then the start is refused as a precondition naming the key and the alias — never sending
    // the operator to run `ssh-add` by hand (n125)
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let said = refused.message();
    assert!(
        said.contains(&login.key_path("id_ed25519"))
            && said.contains(THE_ALIAS)
            && !said.contains("ssh-add"),
        "{said}"
    );
    assert!(!the_agent_holds(&login, "id_ed25519"));
}

#[tokio::test]
async fn a_connection_key_already_in_the_agent_raises_no_prompt() {
    // Given a connection key the daemon host's agent already holds
    let login = a_host_whose_agent_lacks_the_connection_key().whose_agent_holds("id_ed25519");
    let host = TheDaemonHost::of(&login);
    let owner = AnOwner::default();

    // When a start settles it
    settle_the_connection_key(
        &tddy_ssh_key::SshKeyLoader,
        &host,
        &SshShell::new(THE_ALIAS),
        asking(&owner, PromptWait::AtStart),
        &loading_on_the_daemon_host(),
    )
    .await
    .unwrap_or_else(|status| panic!("the key is usable: {}", status.message()));

    // Then nobody was asked
    assert_eq!(owner.asked(), Vec::new());
}
