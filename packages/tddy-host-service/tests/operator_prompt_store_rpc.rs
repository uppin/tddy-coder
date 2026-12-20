//! Acceptance: the operator's prompt store on the daemon that serves their UI (`#vault-prompt` 2/5).
//!
//! The store is session-bound: the operator's own sign-in streams their prompts — the outstanding
//! ones first, then each one issued and each one resolved — answers one in plaintext, or turns it
//! down. An answer is plaintext, so it is taken only from this machine; one from anywhere else is
//! refused and does not spend the prompt. An agent's token can do none of it.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-12-20-vault-prompt-operator-prompt-store.md

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use pretty_assertions::assert_eq;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_host_service::host_prompts::{
    HostPromptRegistry, InMemoryHostPromptRegistry, PendingPrompt, PromptIssue, PromptKind,
    PromptReply, PROMPT_TTL,
};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::service::HostServiceImpl;
use tddy_host_service::test_util::{test_config, TEST_USER};
use tddy_rpc::{Code, Request, RequestMetadata, RequestTransport};
use tddy_service::proto::host::{HostPromptKind, HostPromptOperation};
use tddy_service::proto::operator_prompts::operator_prompt_update::Update;
use tddy_service::proto::operator_prompts::{
    AnswerOperatorPromptRequest, DeclineOperatorPromptRequest, OperatorPrompt,
    OperatorPromptResolution, OperatorPromptService, OperatorPromptUpdate,
    StreamOperatorPromptsRequest,
};
use tempfile::TempDir;

const OPERATOR_TOKEN: &str = "operator-token";
const AGENT_TOKEN: &str = "agent-token";
const ANOTHER_OPERATOR_TOKEN: &str = "another-operator-token";
const ANOTHER_OPERATOR: &str = "somebody-else";
const KEY: &str = "/home/testuser/.ssh/id_ed25519";
const SECRET: &[u8] = b"correct horse battery staple";
/// The longest a test waits for an update the store owes it before calling it missing.
const AN_UPDATE: Duration = Duration::from_secs(5);

/// A daemon serving the operator's UI, with its prompt registry in reach.
struct ADaemon {
    service: HostServiceImpl,
    prompts: Arc<InMemoryHostPromptRegistry>,
    _dir: TempDir,
}

fn a_daemon() -> ADaemon {
    let dir = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let caller_of = |token: &str| match token {
        OPERATOR_TOKEN => Some((TEST_USER, CallerPrincipal::Operator)),
        AGENT_TOKEN => Some((TEST_USER, CallerPrincipal::Agent)),
        ANOTHER_OPERATOR_TOKEN => Some((ANOTHER_OPERATOR, CallerPrincipal::Operator)),
        _ => None,
    };
    let callers: SessionCallerResolver = Arc::new(move |token: &str| {
        caller_of(token).map(|(login, principal)| SessionCaller {
            login: login.to_string(),
            principal,
        })
    });
    let logins: SessionUserResolver =
        Arc::new(move |token: &str| caller_of(token).map(|(login, _)| login.to_string()));
    let service = HostServiceImpl::new(test_config(), dir.path(), logins)
        .with_caller_resolver(callers)
        .with_host_prompts(prompts.clone());
    ADaemon {
        service,
        prompts,
        _dir: dir,
    }
}

/// A call from a dashboard opened at localhost on the daemon's host.
fn from_this_machine() -> RequestMetadata {
    RequestMetadata::over_http_from("127.0.0.1:51234".parse::<SocketAddr>().unwrap(), false)
}

/// A call from a dashboard opened over the LAN.
fn from_the_lan() -> RequestMetadata {
    RequestMetadata::over_http_from("192.168.1.20:51234".parse::<SocketAddr>().unwrap(), false)
}

/// This daemon's own id, as its prompts carry it.
fn this_daemon() -> String {
    local_instance_id_for_config(&test_config())
}

impl ADaemon {
    fn a_key_prompt_for(&self, login: &str) -> PendingPrompt {
        self.prompts
            .issue(login, PromptKind::SshKeyPassphrase, KEY, now_unix_ms())
    }

    async fn the_feed_of(
        &self,
        token: &str,
    ) -> Result<
        impl futures_util::Stream<Item = Result<OperatorPromptUpdate, tddy_rpc::Status>>,
        Code,
    > {
        self.service
            .stream_operator_prompts(Request::with_metadata(
                StreamOperatorPromptsRequest {
                    session_token: token.to_string(),
                },
                from_this_machine(),
            ))
            .await
            .map(tddy_rpc::Response::into_inner)
            .map_err(|status| status.code())
    }

    async fn answer(
        &self,
        metadata: RequestMetadata,
        token: &str,
        daemon_instance_id: &str,
        prompt_id: &str,
    ) -> Result<(bool, String), Code> {
        self.service
            .answer_operator_prompt(Request::with_metadata(
                AnswerOperatorPromptRequest {
                    session_token: token.to_string(),
                    daemon_instance_id: daemon_instance_id.to_string(),
                    prompt_id: prompt_id.to_string(),
                    answer: SECRET.to_vec(),
                },
                metadata,
            ))
            .await
            .map(|response| {
                let response = response.into_inner();
                (response.accepted, response.rejection_reason)
            })
            .map_err(|status| status.code())
    }

    async fn decline(&self, token: &str, prompt_id: &str) -> Result<bool, Code> {
        self.service
            .decline_operator_prompt(Request::with_metadata(
                DeclineOperatorPromptRequest {
                    session_token: token.to_string(),
                    daemon_instance_id: this_daemon(),
                    prompt_id: prompt_id.to_string(),
                },
                from_this_machine(),
            ))
            .await
            .map(|response| response.into_inner().accepted)
            .map_err(|status| status.code())
    }
}

/// The next update on `feed`, within [`AN_UPDATE`].
async fn next_update(
    feed: &mut (impl futures_util::Stream<Item = Result<OperatorPromptUpdate, tddy_rpc::Status>>
              + Unpin),
) -> Update {
    tokio::time::timeout(AN_UPDATE, feed.next())
        .await
        .expect("the store sends the update it owes")
        .expect("the feed is open")
        .expect("an update, not an error")
        .update
        .expect("an update carries an issued or a resolved prompt")
}

/// `prompt` as the store shows it.
fn as_shown(prompt: &PendingPrompt) -> OperatorPrompt {
    OperatorPrompt {
        prompt_id: prompt.prompt_id.clone(),
        daemon_instance_id: this_daemon(),
        kind: HostPromptKind::SshKeyPassphrase as i32,
        subject: KEY.to_string(),
        expires_at_unix_ms: prompt.expires_at_unix_ms,
        session_id: String::new(),
        operation: HostPromptOperation::Unspecified as i32,
        host_key_fingerprint: String::new(),
        standing: 0,
    }
}

#[tokio::test]
async fn the_feed_is_primed_with_the_callers_outstanding_prompts_only() {
    // Given a prompt outstanding for the operator, and one for another operator
    let daemon = a_daemon();
    let outstanding = daemon.a_key_prompt_for(TEST_USER);
    daemon.a_key_prompt_for(ANOTHER_OPERATOR);

    // When the operator opens their feed, and then more prompts are raised — another operator's
    // first, then theirs
    let mut feed = Box::pin(
        daemon
            .the_feed_of(OPERATOR_TOKEN)
            .await
            .expect("their feed"),
    );
    let primed = next_update(&mut feed).await;
    daemon.a_key_prompt_for(ANOTHER_OPERATOR);
    let raised = daemon.a_key_prompt_for(TEST_USER);
    let followed = next_update(&mut feed).await;

    // Then they are shown their outstanding prompt, then their new one — never another's
    assert_eq!(
        (primed, followed),
        (
            Update::Issued(as_shown(&outstanding)),
            Update::Issued(as_shown(&raised))
        )
    );
}

#[tokio::test]
async fn the_feed_reports_each_resolution_answered_expired_withdrawn_declined() {
    // Given the operator's open feed
    let daemon = a_daemon();
    let mut feed = Box::pin(
        daemon
            .the_feed_of(OPERATOR_TOKEN)
            .await
            .expect("their feed"),
    );

    // When four of their prompts end four ways: answered, withdrawn, declined, and expired (a
    // prompt already past its expiry is reaped when the next one is issued)
    let answered = daemon.a_key_prompt_for(TEST_USER);
    daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            &this_daemon(),
            &answered.prompt_id,
        )
        .await
        .expect("an answer is a response");
    let withdrawn = daemon.a_key_prompt_for(TEST_USER);
    daemon.prompts.withdraw(&withdrawn.prompt_id);
    let declined = daemon.a_key_prompt_for(TEST_USER);
    daemon
        .decline(OPERATOR_TOKEN, &declined.prompt_id)
        .await
        .expect("a decline is a response");
    let expired = daemon.prompts.issue_with(PromptIssue {
        issued_for: TEST_USER,
        kind: PromptKind::SshKeyPassphrase,
        subject: KEY,
        ttl: PROMPT_TTL,
        context: None,
        now_unix_ms: now_unix_ms() - 2 * PROMPT_TTL.as_millis() as i64,
    });
    daemon.a_key_prompt_for(TEST_USER);

    // Then the feed reports each resolution, so every dialog showing one of them closes
    let mut resolved = Vec::new();
    while resolved.len() < 4 {
        if let Update::Resolved(update) = next_update(&mut feed).await {
            resolved.push((
                update.prompt_id,
                update.resolution,
                update.daemon_instance_id,
            ));
        }
    }
    resolved.sort();
    let mut expected = vec![
        (
            answered.prompt_id,
            OperatorPromptResolution::Answered as i32,
            this_daemon(),
        ),
        (
            withdrawn.prompt_id,
            OperatorPromptResolution::Cancelled as i32,
            this_daemon(),
        ),
        (
            declined.prompt_id,
            OperatorPromptResolution::Declined as i32,
            this_daemon(),
        ),
        (
            expired.prompt_id,
            OperatorPromptResolution::Expired as i32,
            this_daemon(),
        ),
    ];
    expected.sort();
    assert_eq!(resolved, expected);
}

#[tokio::test]
async fn a_local_plaintext_answer_reaches_the_waiting_operation_once() {
    // Given an operation waiting on the operator's prompt
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);
    let waiting = daemon
        .prompts
        .awaited_answer(&prompt.prompt_id)
        .expect("the operation claims its answer");

    // When the operator answers it on this machine, twice
    let first = daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;
    let second = daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;

    // Then the operation receives the answer as typed, and the prompt takes no second one
    match waiting.await.expect("the answer is delivered") {
        PromptReply::Plaintext(answer) => assert_eq!(answer.as_bytes(), SECRET),
        other => panic!("expected the plaintext answer, got {other:?}"),
    }
    assert_eq!(
        (first, second),
        (
            Ok((true, String::new())),
            Ok((false, "this prompt has already been answered".to_string()))
        )
    );
}

#[tokio::test]
async fn a_non_local_answer_is_refused_and_the_prompt_stays_answerable() {
    // Given the operator's prompt
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);

    // When an answer arrives from a dashboard on the LAN, and then from this machine
    let from_lan = daemon
        .answer(
            from_the_lan(),
            OPERATOR_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;
    let from_here = daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;

    // Then the LAN answer is refused before the prompt is touched, and the local one is taken
    assert_eq!(
        (from_lan, from_here),
        (Err(Code::PermissionDenied), Ok((true, String::new())))
    );
}

#[tokio::test]
async fn an_agents_token_can_neither_read_the_feed_nor_answer() {
    // Given the operator's prompt, and an unknown prompt's refusal for comparison
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);
    let unknown = daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            &this_daemon(),
            "no-such-prompt",
        )
        .await;

    // When the operator's agent asks for the feed, then answers and declines the prompt
    let feed = daemon.the_feed_of(AGENT_TOKEN).await.map(|_| ());
    let answered = daemon
        .answer(
            from_this_machine(),
            AGENT_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;
    let declined = daemon.decline(AGENT_TOKEN, &prompt.prompt_id).await;

    // Then the feed is refused, the answer is refused as an unknown prompt's is, nor is the decline
    // taken — and the operator can still answer it
    assert_eq!(
        (feed, answered, declined),
        (Err(Code::PermissionDenied), unknown, Ok(false))
    );
    assert_eq!(
        daemon
            .answer(
                from_this_machine(),
                OPERATOR_TOKEN,
                &this_daemon(),
                &prompt.prompt_id
            )
            .await,
        Ok((true, String::new()))
    );
}

#[tokio::test]
async fn a_decline_ends_the_waiting_operation_at_once_and_resolves_it_declined() {
    // Given an operation waiting on the operator's prompt
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);
    let waiting = daemon
        .prompts
        .awaited_answer(&prompt.prompt_id)
        .expect("the operation claims its answer");

    // When the operator turns it down
    let declined = daemon.decline(OPERATOR_TOKEN, &prompt.prompt_id).await;

    // Then the operation is told at once, and the prompt is no longer answerable
    let reply = tokio::time::timeout(AN_UPDATE, waiting)
        .await
        .expect("told at once, not at the prompt's expiry")
        .expect("the decline is delivered");
    assert!(matches!(reply, PromptReply::Declined), "got {reply:?}");
    assert_eq!(
        (
            declined,
            daemon.prompts.pending(TEST_USER, now_unix_ms()),
            daemon
                .answer(
                    from_this_machine(),
                    OPERATOR_TOKEN,
                    &this_daemon(),
                    &prompt.prompt_id
                )
                .await
        ),
        (
            Ok(true),
            Vec::new(),
            Ok((false, "this prompt has already been answered".to_string()))
        )
    );
}

#[tokio::test]
async fn a_prompt_of_another_daemon_is_not_answered_here() {
    // Given the operator's prompt on this daemon
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);

    // When an answer names another daemon
    let elsewhere = daemon
        .answer(
            from_this_machine(),
            OPERATOR_TOKEN,
            "another-daemon",
            &prompt.prompt_id,
        )
        .await;

    // Then it is refused (#vault-prompt 4/5 relays peers' prompts), and this daemon's prompt is
    // untouched
    assert_eq!(elsewhere, Err(Code::Unimplemented));
    assert_eq!(
        daemon
            .answer(
                from_this_machine(),
                OPERATOR_TOKEN,
                &this_daemon(),
                &prompt.prompt_id
            )
            .await,
        Ok((true, String::new()))
    );
}

#[tokio::test]
async fn desktop_ipc_is_this_machine_too() {
    // Guard: Tddy Desktop's in-process bridge is the other local route.
    // Given the operator's prompt
    let daemon = a_daemon();
    let prompt = daemon.a_key_prompt_for(TEST_USER);

    // When they answer it in Tddy Desktop
    let answered = daemon
        .answer(
            RequestMetadata::over(RequestTransport::InProcess),
            OPERATOR_TOKEN,
            &this_daemon(),
            &prompt.prompt_id,
        )
        .await;

    // Then it is taken
    assert_eq!(answered, Ok((true, String::new())));
}
