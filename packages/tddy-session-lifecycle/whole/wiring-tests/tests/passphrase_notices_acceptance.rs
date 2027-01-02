//! A session's pending key passphrase reaches its owner's inbox as a session notification, and
//! its resolution follows it (`#key-unlock` 2/7).
//!
//! Real: the host prompt registry, the publisher the daemon registers on it, the session
//! notification bus with a recording subscriber, and a data directory holding the session's
//! `.session.yaml`.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_daemon_kernel::session_notification::{
    PassphraseNotice, SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_daemon_kernel::SessionsBaseResolver;
use tddy_host_service::host_prompts::{
    HostPromptRegistry, InMemoryHostPromptRegistry, PromptAbout, PromptIssue, PromptKind,
};
use tddy_host_service::host_registry::now_unix_ms;
use tddy_session_lifecycle::passphrase_notices::PassphraseNoticePublisher;
use tddy_session_lifecycle::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_ssh_key_api::api::KeyOperation;
use tddy_testing_commons::wait::eventually;

const PROJECT: &str = "project-a";
/// The GitHub user the prompt is raised for, and the OS user they map to.
const ADA_ON_GITHUB: &str = "ada-gh";
const ADA: &str = "ada";
const THIS_HOST: &str = "host-1";
const SESSION: &str = "01900000-0000-7000-8000-AABB00000501";
const THE_KEY: &str = "/home/ada/.ssh/id_ed25519";
/// A safety net for a publish to arrive, not a prediction.
const OBSERVE: Duration = Duration::from_secs(5);

/// A host whose registry tells the daemon's publisher about every prompt, and whose bus records
/// what it publishes.
struct AHost {
    _data_dir: tempfile::TempDir,
    prompts: Arc<InMemoryHostPromptRegistry>,
    published: Arc<RecordingSessionNotificationSubscriber>,
}

fn a_host_with_the_session(name: &str) -> AHost {
    let data_dir = tempfile::tempdir().unwrap();
    let users = data_dir.path().join("users");
    a_session_record(&users.join(ADA), SESSION, name);
    let published = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(published.clone()));
    let sessions_base_for: SessionsBaseResolver =
        Arc::new(move |os_user: &str| Some(users.join(os_user)));
    let publisher = PassphraseNoticePublisher::new(
        tddy_fs_testing::disk_fs(),
        bus,
        Arc::new(|github_user: &str| (github_user == ADA_ON_GITHUB).then(|| ADA.to_string())),
        sessions_base_for,
        None,
        THIS_HOST,
    );
    let prompts =
        Arc::new(InMemoryHostPromptRegistry::new().with_lifecycle_sink(Arc::new(publisher)));
    AHost {
        _data_dir: data_dir,
        prompts,
        published,
    }
}

impl AHost {
    /// The start clone of the session asks for its key's passphrase, waiting `ttl`.
    fn a_start_clone_asks(&self, ttl: Duration) -> String {
        let context = tddy_ssh_key_api::api::PromptContext {
            session_id: Some(SESSION.to_string()),
            operation: tddy_ssh_key_api::api::KeyOperation::Clone,
        };
        let about = PromptAbout::from(&context);
        self.prompts
            .issue_with(PromptIssue {
                issued_for: ADA_ON_GITHUB,
                kind: PromptKind::SshKeyPassphrase,
                subject: THE_KEY,
                ttl,
                context: Some(&about),
                now_unix_ms: now_unix_ms(),
            })
            .prompt_id
    }

    async fn the_notifications(&self, count: usize) -> Vec<SessionNotification> {
        eventually(
            &format!("{count} notification(s) published"),
            OBSERVE,
            || {
                let seen = self.published.received();
                (seen.len() >= count)
                    .then_some(seen.clone())
                    .ok_or_else(|| format!("{seen:?}"))
            },
        )
        .await
    }
}

fn a_session_record(sessions_base: &Path, session_id: &str, name: &str) {
    let session_dir: PathBuf = sessions_base.join("sessions").join(session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    let meta = SessionMetadata {
        owner_subject: None,
        display_name: Some(name.to_string()),
        effort: None,
        session_id: session_id.to_string(),
        project_id: PROJECT.to_string(),
        created_at: "2026-12-09T10:00:00Z".to_string(),
        updated_at: "2026-12-09T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: None,
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: Some("Running".to_string()),
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    };
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &meta)
        .expect("the session's .session.yaml");
}

#[tokio::test]
async fn issuing_a_session_prompt_publishes_a_pending_passphrase_notification_without_the_key_path()
{
    // Given a session named fix-login, owned by ada
    let host = a_host_with_the_session("fix-login");

    // When its start clone asks ada for the key's passphrase
    let prompt_id = host.a_start_clone_asks(Duration::from_secs(120));

    // Then ada's inbox is told the session waits on her: attention required, naming the prompt,
    // its host and the clone — and never the key
    let published = host.the_notifications(1).await;
    let notice = &published[0];
    assert_eq!(
        (
            notice.session_id.as_str(),
            notice.os_user.as_str(),
            notice.label.as_str(),
            notice.kind,
            notice.source,
        ),
        (
            SESSION,
            ADA,
            "fix-login",
            SessionNotificationKind::AttentionRequired,
            SessionNotificationSource::PendingPassphrase,
        )
    );
    let passphrase = notice.passphrase.clone().expect("the pending passphrase");
    assert_eq!(
        (
            passphrase.daemon_instance_id.as_str(),
            passphrase.prompt_id.as_str(),
            passphrase.operation,
            passphrase.resolved,
        ),
        (THIS_HOST, prompt_id.as_str(), KeyOperation::Clone, false)
    );
    assert!(!notice.text.contains(THE_KEY), "{}", notice.text);
}

#[tokio::test]
async fn answering_the_prompt_publishes_its_resolution_as_activity() {
    // Given a session waiting on ada's passphrase
    let host = a_host_with_the_session("fix-login");
    let prompt_id = host.a_start_clone_asks(Duration::from_secs(120));
    host.the_notifications(1).await;

    // When ada answers it
    host.prompts
        .answer(
            &prompt_id,
            ADA_ON_GITHUB,
            b"ciphertext".to_vec(),
            now_unix_ms(),
        )
        .expect("her own prompt takes her answer");

    // Then the same prompt is published again, resolved, as activity
    let published = host.the_notifications(2).await;
    let resolution = &published[1];
    assert_eq!(
        (resolution.kind, resolution.source),
        (
            SessionNotificationKind::Activity,
            SessionNotificationSource::PendingPassphrase
        )
    );
    assert_eq!(
        resolution
            .passphrase
            .as_ref()
            .map(|p: &PassphraseNotice| (p.prompt_id.clone(), p.resolved)),
        Some((prompt_id, true))
    );
}

#[tokio::test]
async fn a_prompt_nobody_answers_publishes_its_resolution_when_it_expires() {
    // Given a session whose prompt lives a quarter of a second
    let host = a_host_with_the_session("fix-login");
    let prompt_id = host.a_start_clone_asks(Duration::from_millis(250));

    // When nobody answers it
    let published = host.the_notifications(2).await;

    // Then its expiry is published as its resolution
    assert_eq!(
        published[1]
            .passphrase
            .as_ref()
            .map(|p| (p.prompt_id.clone(), p.resolved)),
        Some((prompt_id, true))
    );
}

#[tokio::test]
async fn a_prompt_with_no_session_publishes_nothing() {
    // Given the Hosts screen asking ada for a key she is adding — a prompt of no session
    let host = a_host_with_the_session("fix-login");

    // When it is issued, and then a session's start clone asks too
    host.prompts.issue(
        ADA_ON_GITHUB,
        PromptKind::SshKeyPassphrase,
        THE_KEY,
        now_unix_ms(),
    );
    let session_prompt = host.a_start_clone_asks(Duration::from_secs(120));

    // Then the only notification published is the session's: the Hosts screen's prompt, issued
    // first, reached no inbox
    let published = host.the_notifications(1).await;
    assert_eq!(
        published
            .iter()
            .map(|n| n.passphrase.as_ref().map(|p| p.prompt_id.clone()))
            .collect::<Vec<_>>(),
        vec![Some(session_prompt)]
    );
}

// -- a credential vault's passphrase (`#vault-prompt` 3/5) ----------------------------------------

/// What the operator calls the daemon raising the vault prompt.
const DAEMON_LABEL: &str = "workstation";

#[tokio::test]
async fn a_vault_prompt_in_the_inbox_names_the_vault_and_the_daemon() {
    use tddy_accounts_api::api::{
        VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    };
    use tddy_daemon_kernel::session_notification::PassphraseKind;
    use tddy_host_service::askpass::AskpassEndpoint;
    use tddy_host_service::host_keypair::FileHostKeypair;

    // Given a session named fix-login, owned by ada, on a daemon whose askpass endpoint raises
    // its prompts
    let host = a_host_with_the_session("fix-login");
    let keys = tempfile::tempdir().unwrap();
    let endpoint = AskpassEndpoint::new(
        host.prompts.clone(),
        Arc::new(FileHostKeypair::with_fs(
            keys.path(),
            tddy_fs_testing::disk_fs(),
        )),
    );

    // When the session's start asks ada for her locked vault's passphrase (and nobody answers
    // while the inbox is read)
    let asking = endpoint.ask(VaultPassphraseRequest {
        operator: ADA_ON_GITHUB,
        daemon_label: DAEMON_LABEL,
        wait: tddy_ssh_key_api::api::PromptWait::AtStart,
        about: VaultPromptAbout {
            session_id: Some(SESSION.to_string()),
            operation: VaultOperation::SessionStart,
        },
        attempt: 1,
    });
    let published = tokio::select! {
        _ = asking => panic!("nobody answered, so the ask cannot have ended"),
        published = host.the_notifications(1) => published,
    };

    // Then ada's inbox says the session waits on her credential vault on that daemon, as a vault
    // notice — never as a key's
    let notice = &published[0];
    assert_eq!(
        (
            notice.text.as_str(),
            notice.kind,
            notice.source,
            notice.passphrase.as_ref().map(|passphrase| passphrase.kind),
        ),
        (
            "🔐 Session fix-login: waits for your credential vault passphrase on workstation",
            SessionNotificationKind::AttentionRequired,
            SessionNotificationSource::PendingPassphrase,
            Some(PassphraseKind::CredentialVault),
        )
    );
}
