//! Acceptance: a GitHub token GitHub has stopped accepting is remembered against its owner until a
//! fresh sign-in replaces it — the daemon-side half of "the profile icon says sign in again".
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D1)
//! PRD: docs/ft/daemon/session-auth.md (§ A GitHub token GitHub no longer accepts)

use std::collections::BTreeMap;

use tddy_credentials::{
    AccountId, CredentialRecord, ProviderId, SecretString, SessionVaults, FIRST_VERSION,
};

const OPERATOR: &str = "uppin";
const BAD_CREDENTIALS: &str =
    "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials";

fn a_fresh_sign_in_token() -> CredentialRecord {
    CredentialRecord {
        provider: ProviderId::new("github"),
        account: AccountId::new(OPERATOR),
        label: OPERATOR.to_string(),
        secret: SecretString::new("gho_fresh_after_signing_in_again"),
        metadata: BTreeMap::new(),
        updated_at: 1_800_000_000,
        version: FIRST_VERSION,
    }
}

fn open_vaults() -> (tempfile::TempDir, SessionVaults) {
    let storage = tempfile::tempdir().expect("a temporary directory");
    let vaults = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), storage.path());
    vaults
        .retain(OPERATOR, a_fresh_sign_in_token())
        .expect("the first sign-in's token waits for the vault");
    vaults
        .create(OPERATOR, &SecretString::new("correct horse battery staple"))
        .expect("a first passphrase creates the vault");
    (storage, vaults)
}

#[test]
fn a_rejected_token_is_remembered_with_what_github_answered() {
    // Given an operator whose vault is open
    let (_storage, vaults) = open_vaults();

    // When a GitHub call made with their token is answered 401
    vaults.record_github_rejection(OPERATOR, BAD_CREDENTIALS);

    // Then the rejection is readable, naming GitHub's answer
    assert_eq!(
        vaults.github_rejection(OPERATOR).as_deref(),
        Some(BAD_CREDENTIALS)
    );
}

#[test]
fn a_rejection_belongs_to_its_owner_only() {
    // Given one operator's token was rejected
    let (_storage, vaults) = open_vaults();
    vaults.record_github_rejection(OPERATOR, BAD_CREDENTIALS);

    // Then another login reads no rejection
    assert_eq!(vaults.github_rejection("someone-else"), None);
}

#[test]
fn signing_in_again_clears_the_rejection() {
    // Given an operator whose token was rejected
    let (_storage, vaults) = open_vaults();
    vaults.record_github_rejection(OPERATOR, BAD_CREDENTIALS);
    assert!(vaults.github_rejection(OPERATOR).is_some());

    // When a fresh sign-in retains its new token
    vaults
        .retain(OPERATOR, a_fresh_sign_in_token())
        .expect("the fresh token is retained");

    // Then nothing says the token is bad any more
    assert_eq!(vaults.github_rejection(OPERATOR), None);
}
