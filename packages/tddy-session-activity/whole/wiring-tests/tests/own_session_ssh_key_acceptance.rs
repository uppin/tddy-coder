//! `SettleOwnSshKey`: a target session's agent asking the session's daemon to make its git's SSH key
//! usable (`tddy-tools git-ssh` on a target, `#key-unlock` 7/7), authenticated by the session's hook
//! token exactly as `RenameOwnSession` is.
//!
//! The real handler over a real session directory; the host that settles the key is a recording
//! stand-in (its target side is `tddy-agent-launch/tests/target_agent_git_ssh_acceptance.rs`).
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-target-git-key-prd.md

use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_core::toolcall::{SshKeyRequest, SshKeyResponse};
use tddy_daemon_kernel::AgentActivityHub;
use tddy_rpc::{Request, Status};
use tddy_service_interface::proto::activity::{
    ActivityService as _, OwnSshKeyOutcome, SettleOwnSshKeyRequest, SettleOwnSshKeyResponse,
};
use tddy_session_activity::{
    ActivityPorts, ActivityServiceImpl, NoSessionDeltaStores, SessionLabels,
};
use tddy_session_activity_api::api::own_session_ssh_keys::OwnSessionSshKeys;

const OS_USER: &str = "ada";
const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000901";
const HOOK_TOKEN: &str = "tok-own-session-ssh-key";
const THE_REFUSAL: &str = "the key ~/.ssh/id_ed25519 on ssh target build-box could not be loaded";

/// The host's side, answering `answer` and recording every request.
struct ARecordingHost {
    answer: SshKeyResponse,
    asked: Mutex<Vec<(String, String, SshKeyRequest)>>,
}

impl ARecordingHost {
    fn answering(answer: SshKeyResponse) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
        })
    }

    fn asked(&self) -> Vec<(String, String, SshKeyRequest)> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl OwnSessionSshKeys for ARecordingHost {
    async fn settle(
        &self,
        os_user: &str,
        session_id: &str,
        request: SshKeyRequest,
    ) -> SshKeyResponse {
        self.asked
            .lock()
            .unwrap()
            .push((os_user.to_string(), session_id.to_string(), request));
        self.answer.clone()
    }
}

fn the_request() -> SshKeyRequest {
    SshKeyRequest {
        host: "github.com".to_string(),
        options: vec!["-p".to_string(), "22".to_string()],
    }
}

struct NoLabels;

impl SessionLabels for NoLabels {
    fn label_for(&self, _: &Path, session_id: &str) -> String {
        session_id.to_string()
    }
}

/// One daemon host holding one session of a given type, recording a given hook token.
struct AnActivityHost {
    _data_dir: tempfile::TempDir,
    service: ActivityServiceImpl,
}

impl AnActivityHost {
    fn holding(session_type: &str, hook_token: Option<&str>, keys: Arc<ARecordingHost>) -> Self {
        let data_dir = tempfile::tempdir().expect("a temporary data dir");
        let session_dir = data_dir.path().join("sessions").join(SESSION_ID);
        std::fs::create_dir_all(&session_dir).unwrap();
        let hook_token_line = hook_token
            .map(|token| format!("hook_token: {token}\n"))
            .unwrap_or_default();
        std::fs::write(
            session_dir.join(".session.yaml"),
            format!(
                "session_id: {SESSION_ID}\nproject_id: a-project\ncreated_at: \"2026-11-10T10:00:00Z\"\n\
                 updated_at: \"2026-11-10T10:00:00Z\"\nstatus: active\nsession_type: {session_type}\n\
                 repo_path: /home/{OS_USER}/my-feature-branch\n{hook_token_line}"
            ),
        )
        .unwrap();
        let service = ActivityServiceImpl::new(ActivityPorts {
            fs: Arc::new(tddy_fs_testing::DiskFs),
            os_users: Arc::new(|_token: &str| {
                Err(Status::unauthenticated(
                    "no session token is presented on the hook path",
                ))
            }),
            tddy_data_dir: data_dir.path().to_path_buf(),
            activity: Arc::new(AgentActivityHub::default()),
            user_dirs: Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            conversation_frames: Arc::new(
                tddy_daemon_kernel::conversation_frames::ConversationFrames::default(),
            ),
            notifications: None,
            session_labels: Arc::new(NoLabels),
            deltas: Arc::new(NoSessionDeltaStores),
            daemon_instance_id: "host-a".to_string(),
            usage_bindings: Arc::new(|_spec: &str| None),
            wants_activity: None,
        })
        .with_agents(Arc::new(
            tddy_coding_agent_specs::CodingAgentRegistry::builtin()
                .expect("the built-in specs form a registry"),
        ))
        .with_own_session_ssh_keys(keys);
        Self {
            _data_dir: data_dir,
            service,
        }
    }
}

async fn settled_by_its_agent(
    host: &AnActivityHost,
    hook_token: &str,
) -> Result<SettleOwnSshKeyResponse, Status> {
    let request = the_request();
    host.service
        .settle_own_ssh_key(Request::direct(SettleOwnSshKeyRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: hook_token.to_string(),
            os_user: OS_USER.to_string(),
            host: request.host,
            options: request.options,
        }))
        .await
        .map(|response| response.into_inner())
}

#[tokio::test]
async fn an_agent_on_a_target_settles_its_own_sessions_key_through_the_host() {
    // Given a claude-cli session whose host can make the key usable
    let keys = ARecordingHost::answering(SshKeyResponse::ready());
    let host = AnActivityHost::holding("claude-cli", Some(HOOK_TOKEN), keys.clone());

    // When its agent's git asks, presenting the session's hook token
    let answered = settled_by_its_agent(&host, HOOK_TOKEN)
        .await
        .expect("the agent's request is accepted");

    // Then the host was asked for exactly that session and destination, and ssh may run
    assert_eq!(answered.outcome, OwnSshKeyOutcome::Ready as i32);
    assert_eq!(
        keys.asked(),
        vec![(OS_USER.to_string(), SESSION_ID.to_string(), the_request())]
    );
}

#[tokio::test]
async fn a_refusal_reaches_the_agent_with_its_reason() {
    // Given a host that cannot make the key usable
    let keys = ARecordingHost::answering(SshKeyResponse::Refused {
        reason: THE_REFUSAL.to_string(),
    });
    let host = AnActivityHost::holding("claude-cli", Some(HOOK_TOKEN), keys);

    // When the agent's git asks
    let answered = settled_by_its_agent(&host, HOOK_TOKEN)
        .await
        .expect("a refusal is an answer, not an error");

    // Then the agent is told why
    assert_eq!(
        (answered.outcome, answered.reason.as_str()),
        (OwnSshKeyOutcome::Refused as i32, THE_REFUSAL)
    );
}

#[tokio::test]
async fn a_wrong_hook_token_is_refused_and_the_host_is_never_asked() {
    // Given a session, and a caller presenting another token
    let keys = ARecordingHost::answering(SshKeyResponse::ready());
    let host = AnActivityHost::holding("claude-cli", Some(HOOK_TOKEN), keys.clone());

    // When it asks
    let answered = settled_by_its_agent(&host, "not-the-sessions-token").await;

    // Then it is refused, and no key was settled
    assert!(answered.is_err(), "{answered:?}");
    assert_eq!(keys.asked(), Vec::new());
}

#[tokio::test]
async fn a_non_operator_notify_agent_settles_its_own_sessions_key_with_its_hook_token() {
    // Given a codex-cli session (which does not declare operator_notify) with a recorded hook token
    let keys = ARecordingHost::answering(SshKeyResponse::ready());
    let host = AnActivityHost::holding("codex-cli", Some(HOOK_TOKEN), keys.clone());

    // When its agent's git asks to settle its SSH key, presenting its hook token
    let answered = settled_by_its_agent(&host, HOOK_TOKEN)
        .await
        .expect("any CLI agent session holding its hook token may settle its SSH key");

    // Then the host was asked for that session and ssh may run
    assert_eq!(answered.outcome, OwnSshKeyOutcome::Ready as i32);
    assert_eq!(
        keys.asked(),
        vec![(OS_USER.to_string(), SESSION_ID.to_string(), the_request())]
    );
}

#[tokio::test]
async fn a_ready_answer_carries_the_settled_agent_socket_back_to_the_wrapper() {
    // Given a daemon host that settled the key through the OS user's ssh-agent socket
    let agent_socket = "/run/user/1000/openssh_agent";
    let keys = ARecordingHost::answering(SshKeyResponse::ready_with_agent(agent_socket));
    let host = AnActivityHost::holding("claude-cli", Some(HOOK_TOKEN), keys);

    // When its agent's git asks to settle its SSH key
    let answered = settled_by_its_agent(&host, HOOK_TOKEN)
        .await
        .expect("the agent's request is accepted");

    // Then the Ready response carries the settled agent socket so the wrapper can export SSH_AUTH_SOCK
    assert_eq!(answered.outcome, OwnSshKeyOutcome::Ready as i32);
    assert_eq!(answered.agent_socket, agent_socket);
}
