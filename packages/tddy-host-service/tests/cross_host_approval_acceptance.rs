//! The operator approves an action a session on another host sets up on this one
//! (`#remote-deploy` 1/9).
//!
//! The host whose resources are touched raises one prompt, keeps the grant the operator gives for
//! its scope, and refuses on a decline or an unanswered prompt. Grants are listed and revoked over
//! `HostService`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md

use std::sync::Arc;
use std::time::Duration;

use prost::Message;
use tddy_host_service::cross_host_approval::{
    ApprovalOutcome, ApprovalRequest, CrossHostApproval, CrossHostApprovals, GrantScope,
};
use tddy_host_service::host_prompts::{
    HostPromptRegistry, InMemoryHostPromptRegistry, PendingPrompt, PromptKind,
};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_host_service::test_util::{test_service, TEST_TOKEN, TEST_USER};
use tddy_rpc::Request;
use tddy_service_interface::proto::host::{
    CrossHostApprovalAnswer, CrossHostGrantScope, HostService, ListCrossHostGrantsRequest,
    RevokeCrossHostGrantRequest,
};
use tddy_ssh_key_api::api::Passphrase;
use tempfile::TempDir;
use tokio::sync::broadcast;

/// How long a test waits for something that should happen at once.
const A_WHILE: Duration = Duration::from_secs(5);
/// How long an approval prompt stays answerable in the expiry test.
const A_SHORT_TTL: Duration = Duration::from_millis(200);

/// A host holding grants in a temporary tddy home.
struct AHost {
    approvals: Arc<CrossHostApprovals>,
    prompts: Arc<InMemoryHostPromptRegistry>,
    dir: TempDir,
}

fn a_host() -> AHost {
    let dir = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let approvals = Arc::new(CrossHostApprovals::new(
        prompts.clone(),
        dir.path().join("cross-host-grants.json"),
    ));
    AHost {
        approvals,
        prompts,
        dir,
    }
}

/// A request from `session` of project `project` on the Linux host, to deploy to a simulator here.
fn a_request(session: &str, project: &str) -> ApprovalRequest {
    ApprovalRequest {
        issued_for: TEST_USER.to_string(),
        requesting_session_id: session.to_string(),
        requesting_daemon_instance_id: "udoo-instance".to_string(),
        requesting_host_label: "mantas-udoo-ros".to_string(),
        project_id: project.to_string(),
        grant_key: format!("profile-of-{project}"),
        action: "deploy the Android build".to_string(),
        target: "emulator-5554 (Pixel 8)".to_string(),
    }
}

impl AHost {
    /// The same grants file, read by a freshly started host.
    fn restarted(&self) -> CrossHostApprovals {
        CrossHostApprovals::new(
            Arc::new(InMemoryHostPromptRegistry::new()),
            self.dir.path().join("cross-host-grants.json"),
        )
    }

    fn feed(&self) -> broadcast::Receiver<PendingPrompt> {
        self.prompts.subscribe()
    }

    /// Ask for `request` in the background; the handle yields its outcome.
    fn ask(&self, request: ApprovalRequest) -> tokio::task::JoinHandle<ApprovalOutcome> {
        let approvals = Arc::clone(&self.approvals);
        tokio::spawn(async move { approvals.require(request).await })
    }

    fn allow(&self, prompt: &PendingPrompt, scope: CrossHostGrantScope) {
        let answer = CrossHostApprovalAnswer {
            scope: scope as i32,
        }
        .encode_to_vec();
        self.prompts
            .answer_plaintext(
                &prompt.prompt_id,
                TEST_USER,
                Passphrase::from_plaintext(answer),
                now_unix_ms(),
            )
            .expect("the operator's answer is accepted");
    }

    fn decline(&self, prompt: &PendingPrompt) {
        self.prompts
            .decline(&prompt.prompt_id, TEST_USER, now_unix_ms())
            .expect("the operator's decline is accepted");
    }

    /// Ask for `request`, and allow the one prompt it raises with `scope`.
    async fn approved(
        &self,
        request: ApprovalRequest,
        scope: CrossHostGrantScope,
    ) -> ApprovalOutcome {
        let mut feed = self.feed();
        let asked = self.ask(request);
        let prompt = next_prompt(&mut feed).await;
        self.allow(&prompt, scope);
        outcome_of(asked).await
    }
}

async fn next_prompt(feed: &mut broadcast::Receiver<PendingPrompt>) -> PendingPrompt {
    tokio::time::timeout(A_WHILE, feed.recv())
        .await
        .expect("a prompt is raised")
        .expect("the prompt feed is open")
}

async fn outcome_of(asked: tokio::task::JoinHandle<ApprovalOutcome>) -> ApprovalOutcome {
    tokio::time::timeout(A_WHILE, asked)
        .await
        .expect("the request ends once answered")
        .expect("the request does not panic")
}

fn the_scope_of(outcome: &ApprovalOutcome) -> GrantScope {
    match outcome {
        ApprovalOutcome::Approved(grant) => grant.scope,
        other => panic!("expected an approval, got {other:?}"),
    }
}

#[tokio::test]
async fn an_unapproved_cross_host_action_raises_one_prompt_naming_the_session_its_host_the_action_and_the_target(
) {
    // Given
    let host = a_host();
    let mut feed = host.feed();

    // When
    let asked = host.ask(a_request("session-1", "expo-app"));
    let prompt = next_prompt(&mut feed).await;

    // Then
    assert_eq!(prompt.kind, PromptKind::CrossHostApproval);
    assert_eq!(prompt.issued_for, TEST_USER);
    for named in [
        "session-1",
        "mantas-udoo-ros",
        "expo-app",
        "deploy the Android build",
        "emulator-5554 (Pixel 8)",
    ] {
        assert!(
            prompt.subject.contains(named),
            "the subject {:?} names {named:?}",
            prompt.subject
        );
    }
    assert_eq!(host.prompts.pending(TEST_USER, now_unix_ms()).len(), 1);
    host.decline(&prompt);
    outcome_of(asked).await;
}

#[tokio::test]
async fn approving_with_project_scope_lets_the_next_action_of_that_project_through_without_a_prompt(
) {
    // Given
    let host = a_host();
    let first = host
        .approved(
            a_request("session-1", "expo-app"),
            CrossHostGrantScope::Project,
        )
        .await;
    assert_eq!(the_scope_of(&first), GrantScope::Project);
    let mut feed = host.feed();

    // When
    let second = outcome_of(host.ask(a_request("session-2", "expo-app"))).await;

    // Then
    assert_eq!(the_scope_of(&second), GrantScope::Project);
    assert!(
        matches!(feed.try_recv(), Err(broadcast::error::TryRecvError::Empty)),
        "no second prompt is raised"
    );
}

#[tokio::test]
async fn a_session_scoped_grant_does_not_cover_another_session_of_the_same_project() {
    // Given
    let host = a_host();
    host.approved(
        a_request("session-1", "expo-app"),
        CrossHostGrantScope::Session,
    )
    .await;
    let mut feed = host.feed();

    // When
    let asked = host.ask(a_request("session-2", "expo-app"));

    // Then
    let prompt = next_prompt(&mut feed).await;
    assert!(prompt.subject.contains("session-2"));
    host.decline(&prompt);
    assert_eq!(outcome_of(asked).await, ApprovalOutcome::Declined);
}

#[tokio::test]
async fn a_declined_prompt_refuses_the_action_and_records_no_grant() {
    // Given
    let host = a_host();
    let mut feed = host.feed();
    let asked = host.ask(a_request("session-1", "expo-app"));

    // When
    host.decline(&next_prompt(&mut feed).await);

    // Then
    assert_eq!(outcome_of(asked).await, ApprovalOutcome::Declined);
    assert!(host.approvals.grants(TEST_USER).is_empty());
}

#[tokio::test]
async fn an_unanswered_prompt_refuses_the_action_as_expired() {
    // Given
    let dir = TempDir::new().unwrap();
    let prompts = Arc::new(InMemoryHostPromptRegistry::new());
    let approvals = CrossHostApprovals::new(prompts.clone(), dir.path().join("grants.json"))
        .with_prompt_ttl(A_SHORT_TTL);

    // When
    let outcome = tokio::time::timeout(A_WHILE, approvals.require(a_request("s", "expo-app")))
        .await
        .expect("an unanswered prompt ends the request when it expires");

    // Then
    assert_eq!(outcome, ApprovalOutcome::Expired);
    assert!(approvals.grants(TEST_USER).is_empty());
}

#[tokio::test]
async fn a_revoked_grant_asks_again() {
    // Given
    let host = a_host();
    let grant = match host
        .approved(
            a_request("session-1", "expo-app"),
            CrossHostGrantScope::UntilRevoked,
        )
        .await
    {
        ApprovalOutcome::Approved(grant) => grant,
        other => panic!("expected an approval, got {other:?}"),
    };
    assert!(host.approvals.revoke(TEST_USER, &grant.grant_id));
    let mut feed = host.feed();

    // When
    let asked = host.ask(a_request("session-1", "expo-app"));

    // Then
    host.decline(&next_prompt(&mut feed).await);
    assert_eq!(outcome_of(asked).await, ApprovalOutcome::Declined);
}

#[tokio::test]
async fn grants_survive_a_daemon_restart() {
    // Given
    let host = a_host();
    host.approved(
        a_request("session-1", "expo-app"),
        CrossHostGrantScope::UntilRevoked,
    )
    .await;

    // When
    let restarted = host.restarted();

    // Then
    let grants = restarted.grants(TEST_USER);
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].project_id, "expo-app");
    assert_eq!(grants[0].scope, GrantScope::UntilRevoked);
}

#[tokio::test]
async fn the_host_service_lists_the_operators_grants_and_revokes_one() {
    // Given
    let host = a_host();
    host.approved(
        a_request("session-1", "expo-app"),
        CrossHostGrantScope::UntilRevoked,
    )
    .await;
    let service_dir = TempDir::new().unwrap();
    let service = test_service(service_dir.path(), tddy_fs_testing::disk_fs())
        .with_cross_host_approvals(host.approvals.clone());

    // When
    let listed = service
        .list_cross_host_grants(Request::direct(ListCrossHostGrantsRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the operator lists their grants")
        .into_inner()
        .grants;
    let revoked = service
        .revoke_cross_host_grant(Request::direct(RevokeCrossHostGrantRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            grant_id: listed[0].grant_id.clone(),
        }))
        .await
        .expect("the operator revokes their grant")
        .into_inner();

    // Then
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].target, "emulator-5554 (Pixel 8)");
    assert_eq!(listed[0].scope, CrossHostGrantScope::UntilRevoked as i32);
    assert!(revoked.revoked);
    assert!(host.approvals.grants(TEST_USER).is_empty());
}
