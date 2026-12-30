//! Acceptance (`#vault-prompt` 3/5): a wrong vault passphrase counts against one backoff whichever
//! way it was typed — into the vault passphrase prompt a session start raised, or into
//! `UnlockVault` — so the prompt is never an unthrottled second way to guess.
//!
//! The daemon is the real auth service over a real `auth_storage`, sharing one
//! [`UnlockThrottle`] with the real vault gate ([`tddy_accounts::settle_vault`]). The operator is a
//! stand-in who answers every prompt wrongly.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md

mod support;

use std::net::SocketAddr;
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use support::{a_daemon, A_WRONG_PASSPHRASE, THE_LOGIN, THE_PASSPHRASE};
use tddy_accounts::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};
use tddy_credentials::{UnlockThrottle, FREE_WRONG_PASSPHRASES};
use tddy_rpc::{Code, RequestMetadata};
use tddy_ssh_key_api::api::{AskpassOutcome, Passphrase, PromptWait};

/// An operator at the dashboard on the daemon's own machine.
fn from_loopback() -> RequestMetadata {
    RequestMetadata::over_http_from(
        "127.0.0.1:51234".parse::<SocketAddr>().expect("an address"),
        false,
    )
}

/// An operator who answers every vault prompt with the same wrong passphrase.
struct AnOperatorWhoMistypes;

#[async_trait]
impl VaultPassphraseAsker for AnOperatorWhoMistypes {
    async fn ask(&self, _request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        AskpassOutcome::Answer(Passphrase::from_plaintext(
            A_WRONG_PASSPHRASE.as_bytes().to_vec(),
        ))
    }
}

#[tokio::test]
async fn wrong_passphrases_through_the_prompt_and_unlock_vault_share_one_backoff() {
    // The prompt's tries are exactly the free ones, so the next wrong one anywhere is owed a wait.
    assert_eq!(
        u32::from(MAX_VAULT_PASSPHRASE_TRIES),
        FREE_WRONG_PASSPHRASES
    );

    // Given an operator's vault, locked by a restart, on a daemon whose one throttle the prompt
    // and UnlockVault share, and a fresh sign-in
    let daemon = a_daemon();
    daemon.running().sign_in_and_create_the_vault().await;
    let throttle = Arc::new(UnlockThrottle::default());
    let after_restart = daemon.running_sharing(Arc::clone(&throttle));
    let signed_in = after_restart.sign_in().await;

    // When a session start's prompt takes all its tries wrongly
    let prompted = settle_vault(
        &*after_restart.vaults,
        &*throttle,
        "workstation",
        THE_LOGIN,
        VaultPrompting::AskOperator {
            operator: THE_LOGIN,
            asker: &AnOperatorWhoMistypes,
            wait: PromptWait::AtStart,
            about: VaultPromptAbout {
                session_id: None,
                operation: VaultOperation::SessionStart,
            },
        },
    )
    .await
    .map_err(|refusal| refusal.reason);
    // ...and then one more wrong passphrase arrives through UnlockVault, then the right one
    let one_more_wrong = after_restart
        .unlock_vault_from(
            from_loopback(),
            &signed_in.session_token,
            A_WRONG_PASSPHRASE,
            false,
        )
        .await
        .map(|_| ())
        .map_err(|status| status.code);
    let the_right_one = after_restart
        .unlock_vault_from(
            from_loopback(),
            &signed_in.session_token,
            THE_PASSPHRASE,
            false,
        )
        .await
        .map(|_| ())
        .map_err(|status| status.code);

    // Then the prompt gave up on wrong passphrases, and UnlockVault counted them: past the free
    // ones, the right passphrase is held back by the wait they earned
    assert_eq!(
        (prompted, one_more_wrong, the_right_one),
        (
            Err(VaultRefusalReason::WrongPassphrase),
            Err(Code::FailedPrecondition),
            Err(Code::ResourceExhausted),
        )
    );
}
