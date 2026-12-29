//! The vault gate over a real vault: an open one passes without asking its owner.

use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_accounts::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting,
};
use tddy_credentials::{
    AccountId, CredentialRecord, ProviderId, SecretString, SessionVaults, UnlockThrottle,
    VaultState, FIRST_VERSION,
};
use tddy_ssh_key_api::api::{AskpassOutcome, PromptWait};

const THE_OPERATOR: &str = "ada";

/// An owner who would answer anything, counting how often they were asked.
#[derive(Default)]
struct ACountingOwner {
    asked: AtomicUsize,
}

#[async_trait]
impl VaultPassphraseAsker for ACountingOwner {
    async fn ask(&self, _request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        self.asked.fetch_add(1, Ordering::SeqCst);
        AskpassOutcome::Expired
    }
}

#[tokio::test]
async fn settle_vault_on_an_open_vault_asks_nobody() {
    // Given ada's vault, created at her sign-in and open on this daemon
    let dir = tempfile::tempdir().unwrap();
    let vaults = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir.path());
    vaults
        .retain(
            THE_OPERATOR,
            CredentialRecord {
                provider: ProviderId::new("github"),
                account: AccountId::new(THE_OPERATOR),
                label: "Work".to_string(),
                secret: SecretString::new("gho_from_the_sign_in"),
                metadata: Default::default(),
                updated_at: 1,
                version: FIRST_VERSION,
            },
        )
        .unwrap();
    vaults
        .create(
            THE_OPERATOR,
            &SecretString::new("correct horse battery staple"),
        )
        .unwrap();
    let owner = ACountingOwner::default();

    // When a start settles her vault, allowed to ask her
    let settled = settle_vault(
        &vaults,
        &UnlockThrottle::default(),
        "workstation",
        THE_OPERATOR,
        VaultPrompting::AskOperator {
            operator: THE_OPERATOR,
            asker: &owner,
            wait: PromptWait::AtStart,
            about: VaultPromptAbout {
                session_id: None,
                operation: VaultOperation::SessionStart,
            },
        },
    )
    .await;

    // Then it passed, nobody was asked, and the vault is still open
    assert_eq!(
        (
            settled,
            owner.asked.load(Ordering::SeqCst),
            vaults.state(THE_OPERATOR)
        ),
        (Ok(()), 0, VaultState::Open)
    );
}
