//! Acceptance tests: Telegram ↔ GitHub OAuth link and OS-user mapping (PRD Testing Plan).
//!
//! Integration tests for Telegram ↔ GitHub binding and OS-user resolution.

#[path = "support/in_memory_sender.rs"]
mod in_memory_sender;

use in_memory_sender::InMemoryTelegramSender;
use tddy_daemon_kernel::config::{DaemonConfig, UserMapping};
use tddy_github_api::api::provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider};
use tddy_github_session_token::GitHubUser;
use tddy_telegram_control::telegram_github_link::{
    complete_telegram_link_via_stub_exchange, resolved_os_user_for_telegram_workflow,
    TelegramGithubMappingStore, TelegramOAuthStateSigner,
};
use tddy_telegram_control::telegram_session_control::{
    StartWorkflowCommand, TelegramSessionControlHarness,
};

const AUTHORIZED_CHAT: i64 = 424_242;

/// `telegram_oauth_state_roundtrip_binds_telegram_user`
#[test]
fn telegram_oauth_state_roundtrip_binds_telegram_user() {
    // Given
    let signer = TelegramOAuthStateSigner::new(b"01234567890123456789012345678901");
    let uid = 99_887_766u64;

    // When
    let state = signer
        .encode_telegram_user(uid)
        .expect("encode must succeed for a signed state");

    // Then
    assert_eq!(
        signer
            .verify_and_extract_telegram_user(&state)
            .expect("verify valid state"),
        uid
    );
    let mut tampered = state.clone();
    tampered.pop();
    assert!(
        signer.verify_and_extract_telegram_user(&tampered).is_err(),
        "tampered state must fail validation"
    );
}

/// `telegram_link_persists_github_login_across_restart` (reload = new store instance, same path)
#[test]
fn telegram_link_persists_github_login_across_restart() {
    // Given
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("telegram_github_mapping.json");
    let telegram_user_id = 77u64;
    let github_login = "octocat";

    {
        let mut store = TelegramGithubMappingStore::open_on(
            &path,
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
        .expect("open store");
        store
            .put(telegram_user_id, github_login)
            .expect("persist mapping");
    }

    // When
    let store2 =
        TelegramGithubMappingStore::open_on(&path, std::sync::Arc::new(tddy_fs_testing::DiskFs))
            .expect("reopen after simulated restart");

    // Then
    assert_eq!(
        store2.get_github_login(telegram_user_id).as_deref(),
        Some(github_login),
        "lookup after reload must return the same github_login"
    );
}

/// `telegram_start_workflow_uses_os_user_from_github_mapping`
#[test]
fn telegram_start_workflow_uses_os_user_from_github_mapping() {
    // Given
    let config = DaemonConfig {
        users: vec![UserMapping {
            github_user: "mapped-gh".to_string(),
            os_user: "mapped-os".to_string(),
        }]
        .into(),
        ..DaemonConfig::default()
    };

    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("map.json");
    let mut store =
        TelegramGithubMappingStore::open_on(&path, std::sync::Arc::new(tddy_fs_testing::DiskFs))
            .expect("open");
    store
        .put(42, "mapped-gh")
        .expect("link telegram user to github login");

    // When / Then
    assert_eq!(
        resolved_os_user_for_telegram_workflow(&config, &store, 42).as_deref(),
        Some("mapped-os"),
        "spawn and session paths must use the OS user from daemon users: mapping for the linked GitHub login"
    );
}

/// `telegram_unlinked_user_receives_explicit_error`
#[tokio::test]
async fn telegram_unlinked_user_receives_explicit_error() {
    // Given
    let tmp = tempfile::tempdir().expect("tempdir");
    let sender = std::sync::Arc::new(InMemoryTelegramSender::new());
    let mapping_path = tmp.path().join("telegram_github_mapping.json");
    let mut harness = TelegramSessionControlHarness::with_telegram_github_link(
        vec![AUTHORIZED_CHAT],
        tmp.path().to_path_buf(),
        sender.clone(),
        mapping_path,
        tddy_fs_testing::disk_fs(),
    );

    let cmd = StartWorkflowCommand {
        chat_id: AUTHORIZED_CHAT,
        user_id: 101,
        prompt: "feature without github link".to_string(),
    };

    // When / Then
    match harness.handle_start_workflow(cmd).await {
        Err(e) => {
            let s = e.to_string().to_lowercase();
            assert!(
                s.contains("link") || s.contains("github") || s.contains("auth"),
                "unlinked user must get an explicit instruction to connect GitHub; got: {e}"
            );
        }
        Ok(outcome) => {
            panic!(
                "expected start-workflow to fail for a Telegram user without a completed GitHub link; got Ok (session_id={}, silent success is forbidden)",
                outcome.session_id
            );
        }
    }
}

/// A GitHub completing one code as one fixed user — the stub-exchange path the linking serves,
/// without `tddy-github`'s own stub provider, whose behaviour is tested in `tddy-github`.
struct AGitHubCompletingOneCode {
    code: &'static str,
    user: GitHubUser,
}

#[async_trait::async_trait]
impl GitHubOAuthProvider for AGitHubCompletingOneCode {
    fn authorize_url(&self) -> Result<(String, String), String> {
        Ok((
            "https://github.invalid/authorize".to_string(),
            "state".to_string(),
        ))
    }

    async fn exchange_code(&self, code: &str, state: &str) -> Result<(String, GitHubUser), String> {
        if code == self.code && state == "state" {
            Ok(("access-token".to_string(), self.user.clone()))
        } else {
            Err(format!("no user registered for code '{code}'"))
        }
    }

    async fn start_device_login(&self) -> Result<DeviceLoginStart, String> {
        Err("AGitHubCompletingOneCode scripts no device login".to_string())
    }

    async fn poll_device_login(&self, _device_code: &str) -> Result<DeviceLoginPoll, String> {
        Err("AGitHubCompletingOneCode scripts no device login".to_string())
    }

    fn issues_usable_access_token(&self) -> bool {
        false
    }
}

/// `stub_github_exchange_maps_stub_login_for_telegram`
#[test]
fn stub_github_exchange_maps_stub_login_for_telegram() {
    // Given
    let login = "stubby-user";
    let stub = AGitHubCompletingOneCode {
        code: "stub-code-1",
        user: GitHubUser {
            id: 42,
            login: login.to_string(),
            avatar_url: format!("https://github.com/{login}.png"),
            name: login.to_string(),
        },
    };

    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("map.json");
    let mut store =
        TelegramGithubMappingStore::open_on(&path, std::sync::Arc::new(tddy_fs_testing::DiskFs))
            .expect("open");
    let telegram_user_id = 500u64;

    // When
    let resolved_login = complete_telegram_link_via_stub_exchange(
        &stub,
        "stub-code-1",
        telegram_user_id,
        &mut store,
    )
    .expect("stub exchange must complete linking like production OAuth");

    // Then
    assert_eq!(resolved_login, login);
    assert_eq!(
        store.get_github_login(telegram_user_id).as_deref(),
        Some(login)
    );

    let config = DaemonConfig {
        users: vec![UserMapping {
            github_user: login.to_string(),
            os_user: "stub-os".to_string(),
        }]
        .into(),
        ..DaemonConfig::default()
    };
    assert_eq!(
        resolved_os_user_for_telegram_workflow(&config, &store, telegram_user_id).as_deref(),
        Some("stub-os")
    );
}
