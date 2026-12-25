//! The diamond `tddy-accounts -> :api <- tddy-credential-sync`: a wiring node that depends on the
//! implementation and on a consumer of `:api` links once, and the types unify.
//!
//! The test serves a real `SyncJournal` to accounts' `SyncStatusSource` over the interface types
//! alone, and asserts the worst-status-wins ordering end to end. If the implementation and the
//! interface disagreed on what `AccountSyncSummary` is, this target would not link.

use tddy_accounts::SyncStatusSource;
use tddy_credential_sync::{RefusalReason, SyncJournal, SyncStatus};
use tddy_credential_sync_api::api::{AccountSyncSummary, PeerId, RecordKey};
use tddy_credentials_api::api::{AccountId, ProviderId};

struct Journal(SyncJournal);

impl SyncStatusSource for Journal {
    fn status_for(&self, provider: &ProviderId, account: &AccountId) -> Option<AccountSyncSummary> {
        self.0
            .account_summary(&RecordKey::new(provider.clone(), account.clone()))
    }
}

fn key() -> (ProviderId, AccountId, RecordKey) {
    let provider = ProviderId::new("github");
    let account = AccountId::new("octocat");
    let key = RecordKey::new(provider.clone(), account.clone());
    (provider, account, key)
}

#[test]
fn nothing_attempted_is_none() {
    let source = Journal(SyncJournal::new());
    let (provider, account, _) = key();
    assert_eq!(source.status_for(&provider, &account), None);
}

#[test]
fn worst_status_wins_across_peers() {
    let mut journal = SyncJournal::new();
    let (provider, account, key) = key();
    journal.note(&PeerId::new("peer-a"), &key, SyncStatus::Sent, 1);
    journal.note(&PeerId::new("peer-b"), &key, SyncStatus::Conflict, 2);
    let source = Journal(journal);
    assert_eq!(
        source.status_for(&provider, &account),
        Some(AccountSyncSummary::Conflict)
    );
}

#[test]
fn a_refusal_outranks_everything() {
    let mut journal = SyncJournal::new();
    let (provider, account, key) = key();
    journal.note(&PeerId::new("peer-a"), &key, SyncStatus::Acknowledged, 1);
    journal.note(
        &PeerId::new("peer-b"),
        &key,
        SyncStatus::Refused(RefusalReason::GroupSecretMismatch),
        2,
    );
    let source = Journal(journal);
    assert_eq!(
        source.status_for(&provider, &account),
        Some(AccountSyncSummary::Refused)
    );
}
