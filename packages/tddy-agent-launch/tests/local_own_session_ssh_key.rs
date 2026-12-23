//! Integration: a local CLI session (no toolcall socket, `target: None`) settles its git SSH key
//! on the daemon host through `OwnSessionSshKeys` (`DaemonOwnSessionSshKeys`), asks its recorded
//! owner mid-session, loads the key into the OS user's agent, and returns that agent's socket so
//! `tddy-tools git-ssh` can export `SSH_AUTH_SOCK`.
//!
//! Real: `sshd`, `ssh-keygen`, `ssh-agent`, `tddy-askpass`, `AskpassEndpoint`,
//! `DaemonOwnSessionSshKeys`. Scripted: the owner answering the passphrase prompt.

#[allow(dead_code)]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pretty_assertions::assert_eq;
use support::rig::{a_clone_rig, OPERATOR};
use support::sshd::an_sshd;
use support::{built_binary, current_os_user};
use tddy_agent_launch::tab_target_shell::{TabTarget, TabTargetShell};
use tddy_agent_launch::target_ssh_key::{DaemonOwnSessionSshKeys, OwnSessionSshKeyDeps};
use tddy_core::toolcall::SshKeyResponse;
use tddy_host_service::host_prompts::PromptAbout;
use tddy_host_service::ssh_agent::AgentSocketResolver;
use tddy_rpc::Status;
use tddy_session_activity::service::own_session_ssh_key::OwnSessionSshKeys as _;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key::{KeyLifetime, KeyLoading, KeyOperation, KeySite, PromptContext};

const PASSPHRASE: &str = "correct horse battery staple";
const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000C01";

/// Resolves every OS user to the test's running `ssh-agent` socket.
struct FixedAgentSocket(PathBuf);

impl AgentSocketResolver for FixedAgentSocket {
    fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(Some(self.0.clone()))
    }
}

/// Stand-in target resolver for a local-only test: mirrors `SessionTargetShells` refusing a
/// session that records no target.
struct LocalOnlyTargetShells;

impl TabTargetShell for LocalOnlyTargetShells {
    fn target_of(&self, _session_dir: &Path, _subject: &str) -> Result<TabTarget, Status> {
        Err(Status::failed_precondition(format!(
            "session {SESSION_ID} records no target"
        )))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_sessions_own_ssh_key_settles_on_the_daemon_host_and_returns_the_agent_socket() {
    // TODO(#bazel-rust-2 git-stub-merge): real-ssh transport (sshd, keys, passphrases); the stub refuses ssh:// by scope, and pack bytes must be genuine
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a local CLI session recording its owner and no target, a passphrase-protected key not
    // yet in the OS user's agent, and an owner who answers the prompt
    let sshd = an_sshd()
        .authorizing_a_passphrase_protected_key(PASSPHRASE)
        .started();
    let rig = a_clone_rig(sshd, PASSPHRASE).await;
    let data_dir = tempfile::tempdir().expect("a temporary tddy data dir");
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(data_dir.path(), SESSION_ID);
    std::fs::create_dir_all(&session_dir).expect("session dir");
    let meta = tddy_core::SessionMetadata {
        owner_subject: Some(OPERATOR.to_string()),
        target: None,
        ..tddy_session_split::service_util::starting_session_metadata(
            SESSION_ID,
            "proj-1",
            "claude-cli",
        )
    };
    tddy_core::write_session_metadata(&session_dir, &meta).expect("write session metadata");
    let settler = DaemonOwnSessionSshKeys {
        deps: OwnSessionSshKeyDeps {
            tddy_data_dir: data_dir.path().to_path_buf(),
            tab_target_shell: Arc::new(LocalOnlyTargetShells),
            spawn_backend: SpawnBackendChoice::ForkedWorker,
            agent_sockets: Arc::new(FixedAgentSocket(rig.agent.socket().to_path_buf())),
            asker: Some(rig.endpoint.clone()),
            daemon_host_loading: KeyLoading {
                lifetime: KeyLifetime::default(),
                site: KeySite::DaemonHost {
                    askpass: built_binary("tddy-askpass"),
                },
            },
            target_loading: KeyLoading {
                lifetime: KeyLifetime::default(),
                site: KeySite::Target,
            },
        },
    };

    // When the session's wrapper settles its SSH key through OwnSessionSshKeys
    let answer = settler
        .settle(&current_os_user(), SESSION_ID, rig.the_wrappers_request())
        .await;

    // Then the owner was asked once mid-session for this session's agent git, the key is loaded
    // into the OS user's agent, and Ready carries that exact agent socket back to the wrapper
    assert_eq!(
        answer,
        SshKeyResponse::ready_with_agent(rig.agent.socket().display().to_string())
    );
    let raised = rig.operator.prompts_raised();
    assert_eq!(raised.len(), 1, "{raised:?}");
    assert_eq!(
        raised[0].context,
        Some(PromptAbout::from(&PromptContext {
            session_id: Some(SESSION_ID.to_string()),
            operation: KeyOperation::AgentGit,
        }))
    );
    assert_eq!(rig.agent.fingerprints(), vec![rig.sshd.key_fingerprint()]);
}
