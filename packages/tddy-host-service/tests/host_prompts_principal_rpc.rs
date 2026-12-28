//! Host prompts answer to the operator alone (`#key-unlock` 3/7).
//!
//! An agent's session token acts for its operator's login, so a handler that only resolves the
//! login cannot tell the two apart: an agent could read its operator's pending prompts and spend
//! their one answer — setting a key passphrase. These pin that only the operator's own credential
//! streams, answers or raises a host prompt; an agent's or a daemon relay's is refused.
//!
//! A forwarded call carries the caller's token whole, so the serving peer's own gate is the one
//! these exercise.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-principal-prd.md

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tddy_daemon_kernel::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_host_service::host_prompts::{HostPromptRegistry, InMemoryHostPromptRegistry, PromptKind};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_rpc::{Code, Request};
use tddy_service::proto::host::{
    AddHostKeyRequest, AnswerHostPromptRequest, HostService, StreamHostPromptsRequest,
};
use tempfile::TempDir;

/// The operator's own sign-in, an agent's token and a daemon's relay token — all for one login.
const OPERATOR_TOKEN: &str = "operator-token";
const AGENT_TOKEN: &str = "agent-token";
const RELAY_TOKEN: &str = "relay-token";
/// How long a refusal may take before the test calls the call a wait for an answer.
const A_REFUSAL: Duration = Duration::from_secs(5);

/// A host whose three tokens all resolve to the operator's login, told which is which.
struct AHost {
    service: HostServiceImpl,
    prompts: Arc<InMemoryHostPromptRegistry>,
    _dir: TempDir,
}

fn a_host() -> AHost {
    let dir = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let principal_of = |token: &str| match token {
        OPERATOR_TOKEN => Some(CallerPrincipal::Operator),
        AGENT_TOKEN => Some(CallerPrincipal::Agent),
        RELAY_TOKEN => Some(CallerPrincipal::Relay),
        _ => None,
    };
    let callers: SessionCallerResolver = Arc::new(move |token: &str| {
        principal_of(token).map(|principal| SessionCaller {
            login: TEST_USER.to_string(),
            principal,
        })
    });
    let logins: SessionUserResolver =
        Arc::new(move |token: &str| principal_of(token).map(|_| TEST_USER.to_string()));
    let service = HostServiceImpl::new(
        test_config(tddy_fs_testing::disk_fs()),
        dir.path(),
        logins,
        tddy_fs_testing::disk_fs(),
    )
    .with_caller_resolver(callers)
    .with_host_prompts(prompts.clone());
    AHost {
        service,
        prompts,
        _dir: dir,
    }
}

impl AHost {
    /// A key passphrase prompt raised for the operator.
    fn a_prompt_for_the_operator(&self) -> String {
        self.prompts
            .issue(
                TEST_USER,
                PromptKind::SshKeyPassphrase,
                "/home/testdev/.ssh/id_ed25519",
                now_unix_ms(),
            )
            .prompt_id
    }

    async fn answer_with(&self, token: &str, prompt_id: &str) -> (bool, String) {
        let answered = self
            .service
            .answer_host_prompt(Request::direct(AnswerHostPromptRequest {
                session_token: token.to_string(),
                daemon_instance_id: String::new(),
                prompt_id: prompt_id.to_string(),
                encrypted_answer: b"ciphertext".to_vec(),
                decline: false,
            }))
            .await
            .expect("an answer is a response, refused or not")
            .into_inner();
        (answered.accepted, answered.rejection_reason)
    }

    async fn stream_with(&self, token: &str) -> Result<(), Code> {
        self.service
            .stream_host_prompts(Request::direct(StreamHostPromptsRequest {
                session_token: token.to_string(),
                daemon_instance_id: String::new(),
            }))
            .await
            .map(|_| ())
            .map_err(|status| status.code())
    }
}

#[tokio::test]
async fn an_agent_token_is_refused_the_operators_prompt_feed() {
    // Given a host with a prompt pending for the operator
    let host = a_host();
    host.a_prompt_for_the_operator();

    // When the operator's agent asks for the feed with its own token
    let streamed = host.stream_with(AGENT_TOKEN).await;

    // Then it is refused: the feed names key paths the operator typed, and is theirs alone
    assert_eq!(streamed, Err(Code::PermissionDenied));
}

#[tokio::test]
async fn a_relay_token_is_refused_like_an_agent() {
    // Given a host, and a daemon's relay token for the operator's login
    let host = a_host();

    // When it asks for the prompt feed
    let streamed = host.stream_with(RELAY_TOKEN).await;

    // Then it is refused as an agent's is
    assert_eq!(streamed, Err(Code::PermissionDenied));
}

#[tokio::test]
async fn an_agent_token_cannot_answer_and_the_prompt_keeps_its_answer_for_the_operator() {
    // Given a prompt pending for the operator, and an unknown prompt id's refusal for comparison
    let host = a_host();
    let prompt_id = host.a_prompt_for_the_operator();
    let (_, unknown) = host.answer_with(OPERATOR_TOKEN, "no-such-prompt").await;

    // When the operator's agent answers it
    let (accepted, refused_because) = host.answer_with(AGENT_TOKEN, &prompt_id).await;

    // Then it is refused exactly as an unknown prompt is, and the operator can still answer it
    assert_eq!((accepted, refused_because), (false, unknown));
    assert_eq!(
        host.answer_with(OPERATOR_TOKEN, &prompt_id).await,
        (true, String::new())
    );
}

#[tokio::test]
async fn an_agent_token_cannot_raise_an_add_key_prompt() {
    // Given a host
    let host = a_host();

    // When the operator's agent asks it to add a key to the operator's agent
    let added = tokio::time::timeout(
        A_REFUSAL,
        host.service
            .add_host_key(Request::direct(AddHostKeyRequest {
                session_token: AGENT_TOKEN.to_string(),
                daemon_instance_id: String::new(),
                subject: "/home/testdev/.ssh/id_ed25519".to_string(),
            })),
    )
    .await
    .expect("refused at once, not left waiting on a prompt for the operator");

    // Then it is refused, and no prompt was raised for the operator
    assert_eq!(
        added.map(|_| ()).map_err(|status| status.code()),
        Err(Code::PermissionDenied)
    );
    assert_eq!(host.prompts.pending(TEST_USER, now_unix_ms()), Vec::new());
}

#[tokio::test]
async fn the_operators_own_token_streams_and_answers_as_before() {
    // Given a prompt pending for the operator
    let host = a_host();
    let prompt_id = host.a_prompt_for_the_operator();

    // When the operator subscribes with their own sign-in
    let mut feed = host
        .service
        .stream_host_prompts(Request::direct(StreamHostPromptsRequest {
            session_token: OPERATOR_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the operator's own feed")
        .into_inner();

    // Then they are shown it and their answer is taken
    let shown = tokio::time::timeout(A_REFUSAL, feed.next())
        .await
        .expect("the pending prompt is shown")
        .expect("the feed is open")
        .expect("a prompt");
    assert_eq!(shown.prompt_id, prompt_id);
    assert_eq!(
        host.answer_with(OPERATOR_TOKEN, &prompt_id).await,
        (true, String::new())
    );
}
