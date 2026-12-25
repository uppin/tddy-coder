//! What `accounts.AccountsService` must answer, over a store that is not the vault.
//!
//! The store is an in-memory fake rather than a real `SessionVault`: `#keyring` 3/9's vault can only
//! be obtained by sealing a file under a passphrase, so a test built on one would be exercising that
//! crate's cryptography rather than anything this crate owes.

#![allow(unexpected_cfgs)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use pretty_assertions::assert_eq;
use prost::Message;
use tddy_accounts::{
    build_accounts_entry, AccountStore, AccountsError, AccountsServiceImpl, SyncStatusSource,
};
#[cfg(tddy_bazel_api)]
use tddy_credential_sync_api::api::AccountSyncSummary;
#[cfg(not(tddy_bazel_api))]
use tddy_credential_sync::api::AccountSyncSummary;
use tddy_credentials::{AccountId, CredentialRecord, ProviderId, SecretString, FIRST_VERSION};
use tddy_rpc::{Code, Request, Status};
use tddy_service::proto::accounts::{
    AccountsService, ListAccountsRequest, ListAccountsResponse, RemoveAccountRequest,
    RemoveAccountResponse, SetAccountLabelRequest, SetAccountLabelResponse, SyncStatus,
};

const ADAS_SESSION: &str = "session-token-for-ada";

// ---------------------------------------------------------------------------------------------
// Builders

/// One credential, as the store hands it out. `secret` is deliberately recognisable: two tests look
/// for it in places it must never appear.
fn a_credential(provider: &str, account: &str, label: &str) -> CredentialRecord {
    let mut metadata = BTreeMap::new();
    metadata.insert("subject".to_string(), format!("{account}-at-{provider}"));

    CredentialRecord {
        provider: ProviderId::new(provider),
        account: AccountId::new(account),
        label: label.to_string(),
        secret: SecretString::new(format!("shhh-{provider}-{account}")),
        metadata,
        updated_at: 1_726_700_000,
        version: FIRST_VERSION,
    }
}

/// A store that answers out of memory. Holds whatever records it was given, or one of the
/// refusals, and mutates in place so a rename or a removal is observable in the next listing.
struct AnInMemoryAccountStore {
    session: String,
    records: Mutex<Vec<CredentialRecord>>,
    refusal: Option<AccountsError>,
}

fn an_account_store() -> AnInMemoryAccountStore {
    AnInMemoryAccountStore {
        session: ADAS_SESSION.to_string(),
        records: Mutex::new(Vec::new()),
        refusal: None,
    }
}

impl AnInMemoryAccountStore {
    fn holding(self, record: CredentialRecord) -> Self {
        self.records.lock().unwrap().push(record);
        self
    }

    fn locked(mut self) -> Self {
        self.refusal = Some(AccountsError::Locked);
        self
    }

    fn without_a_vault_yet(mut self) -> Self {
        self.refusal = Some(AccountsError::Uninitialized);
        self
    }

    fn unreadable(mut self, reason: &str) -> Self {
        self.refusal = Some(AccountsError::Unavailable(reason.to_string()));
        self
    }

    /// The store's own order, which `ListAccounts` groups without re-sorting.
    fn sorted(&self) -> Vec<CredentialRecord> {
        let mut records = self.records.lock().unwrap().clone();
        records.sort_by(|left, right| {
            (left.provider.as_str(), left.account.as_str())
                .cmp(&(right.provider.as_str(), right.account.as_str()))
        });
        records
    }

    fn answer_for(&self, session_token: &str) -> Option<AccountsError> {
        self.refusal
            .clone()
            .or_else(|| (session_token != self.session).then_some(AccountsError::NoSuchSession))
    }
}

impl AccountStore for AnInMemoryAccountStore {
    fn list(&self, session_token: &str) -> Result<Vec<CredentialRecord>, AccountsError> {
        self.answer_for(session_token)
            .map_or_else(|| Ok(self.sorted()), Err)
    }

    fn set_label(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
        label: &str,
    ) -> Result<CredentialRecord, AccountsError> {
        self.answer_for(session_token).map_or_else(
            || {
                let mut records = self.records.lock().unwrap();
                let found = records
                    .iter_mut()
                    .find(|record| &record.provider == provider && &record.account == account)
                    .ok_or_else(|| AccountsError::NotFound {
                        provider: provider.clone(),
                        account: account.clone(),
                    })?;
                found.label = label.to_string();
                Ok(found.clone())
            },
            Err,
        )
    }

    fn remove(
        &self,
        session_token: &str,
        provider: &ProviderId,
        account: &AccountId,
    ) -> Result<(), AccountsError> {
        self.answer_for(session_token).map_or_else(
            || {
                self.records
                    .lock()
                    .unwrap()
                    .retain(|record| &record.provider != provider || &record.account != account);
                Ok(())
            },
            Err,
        )
    }
}

/// A `#keyring` 6/9 sync standing, fixed per `(provider, account)` — enough to pin the RPC
/// mapping without a real `SyncJournal` or `SyncEngine`.
struct AFakeSyncStatusSource {
    statuses: BTreeMap<(String, String), AccountSyncSummary>,
}

fn a_sync_status_source() -> AFakeSyncStatusSource {
    AFakeSyncStatusSource {
        statuses: BTreeMap::new(),
    }
}

impl AFakeSyncStatusSource {
    fn reporting(mut self, provider: &str, account: &str, status: AccountSyncSummary) -> Self {
        self.statuses
            .insert((provider.to_string(), account.to_string()), status);
        self
    }
}

impl SyncStatusSource for AFakeSyncStatusSource {
    fn status_for(&self, provider: &ProviderId, account: &AccountId) -> Option<AccountSyncSummary> {
        self.statuses
            .get(&(provider.as_str().to_string(), account.as_str().to_string()))
            .copied()
    }
}

// ---------------------------------------------------------------------------------------------
// Asking the service

fn a_service(store: AnInMemoryAccountStore) -> AccountsServiceImpl<AnInMemoryAccountStore> {
    AccountsServiceImpl::new(Arc::new(store))
}

fn a_service_with_sync_status(
    store: AnInMemoryAccountStore,
    source: AFakeSyncStatusSource,
) -> AccountsServiceImpl<AnInMemoryAccountStore> {
    AccountsServiceImpl::new(Arc::new(store)).with_sync_status(Arc::new(source))
}

async fn listing_from(
    store: AnInMemoryAccountStore,
    session_token: &str,
) -> Result<ListAccountsResponse, Status> {
    listing_from_service(a_service(store), session_token).await
}

async fn listing_from_service(
    service: AccountsServiceImpl<AnInMemoryAccountStore>,
    session_token: &str,
) -> Result<ListAccountsResponse, Status> {
    service
        .list_accounts(Request::direct(ListAccountsRequest {
            session_token: session_token.to_string(),
        }))
        .await
        .map(tddy_rpc::Response::into_inner)
}

async fn rename_in(
    store: AnInMemoryAccountStore,
    provider: &str,
    account_id: &str,
    label: &str,
) -> Result<SetAccountLabelResponse, Status> {
    a_service(store)
        .set_account_label(Request::direct(SetAccountLabelRequest {
            session_token: ADAS_SESSION.to_string(),
            provider: provider.to_string(),
            account_id: account_id.to_string(),
            label: label.to_string(),
        }))
        .await
        .map(tddy_rpc::Response::into_inner)
}

async fn removal_in(
    store: AnInMemoryAccountStore,
    provider: &str,
    account_id: &str,
) -> Result<RemoveAccountResponse, Status> {
    a_service(store)
        .remove_account(Request::direct(RemoveAccountRequest {
            session_token: ADAS_SESSION.to_string(),
            provider: provider.to_string(),
            account_id: account_id.to_string(),
        }))
        .await
        .map(tddy_rpc::Response::into_inner)
}

/// Every provider name in the answer, and the account ids under each — the shape a screen draws.
fn grouping_of(response: &ListAccountsResponse) -> Vec<(String, Vec<String>)> {
    response
        .providers
        .iter()
        .map(|group| {
            (
                group.provider.clone(),
                group
                    .accounts
                    .iter()
                    .map(|account| account.account_id.clone())
                    .collect(),
            )
        })
        .collect()
}

/// Which of the four outcomes a screen tells apart a listing came back as.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Listed { providers: usize },
    Uninitialized,
    Locked,
    Error(Code),
}

fn outcome_of(listing: Result<ListAccountsResponse, Status>) -> Outcome {
    match listing {
        Err(status) => Outcome::Error(status.code),
        Ok(response) if response.vault_uninitialized => Outcome::Uninitialized,
        Ok(response) if response.vault_locked => Outcome::Locked,
        Ok(response) => Outcome::Listed {
            providers: response.providers.len(),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Tests

#[tokio::test]
async fn listing_groups_the_stores_records_by_provider() {
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .holding(a_credential("cloudflare", "zoe", "Zone admin"))
        .holding(a_credential("github", "bob", "Bob the bot"));

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing
            .map_err(|status| status.message)
            .map(|response| grouping_of(&response)),
        Ok(vec![
            ("cloudflare".to_string(), vec!["zoe".to_string()]),
            (
                "github".to_string(),
                vec!["ada".to_string(), "bob".to_string()]
            ),
        ])
    );
}

#[tokio::test]
async fn a_listing_carries_the_label_and_the_subject_and_not_the_secret() {
    // Given
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing.map_err(|status| status.message).map(|response| {
            let account = response.providers[0].accounts[0].clone();
            (account.label, account.subject, account.has_secret)
        }),
        Ok(("Ada at work".to_string(), "ada-at-github".to_string(), true))
    );
}

#[tokio::test]
async fn no_byte_of_a_listing_on_the_wire_is_a_secret() {
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .holding(a_credential("cloudflare", "zoe", "Zone admin"));

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing.map_err(|status| status.message).map(|response| {
            let wire = String::from_utf8_lossy(&response.encode_to_vec()).to_string();
            (
                wire.contains("shhh-github-ada"),
                wire.contains("shhh-cloudflare-zoe"),
            )
        }),
        Ok((false, false))
    );
}

#[tokio::test]
async fn a_store_that_opened_and_holds_nothing_is_not_reported_as_locked() {
    // Given
    let store = an_account_store();

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing.map_err(|status| status.message).map(|response| (
            response.providers.len(),
            response.vault_locked,
            response.vault_uninitialized
        )),
        Ok((0, false, false))
    );
}

#[tokio::test]
async fn a_locked_vault_is_reported_as_locked_rather_than_as_an_empty_one() {
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .locked();

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing.map_err(|status| status.message).map(|response| (
            response.providers.len(),
            response.vault_locked,
            response.vault_uninitialized
        )),
        Ok((0, true, false))
    );
}

#[tokio::test]
async fn a_subject_with_no_vault_yet_is_reported_as_uninitialized_rather_than_as_an_empty_one() {
    // Given
    let store = an_account_store().without_a_vault_yet();

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing.map_err(|status| status.message).map(|response| (
            response.providers.len(),
            response.vault_locked,
            response.vault_uninitialized
        )),
        Ok((0, false, true))
    );
}

#[tokio::test]
async fn empty_uninitialized_locked_and_unreadable_are_four_different_answers() {
    // Given
    let empty = an_account_store();
    let uninitialized = an_account_store().without_a_vault_yet();
    let locked = an_account_store().locked();
    let unreadable = an_account_store().unreadable("the vault file is truncated");

    // When
    let outcomes = vec![
        outcome_of(listing_from(empty, ADAS_SESSION).await),
        outcome_of(listing_from(uninitialized, ADAS_SESSION).await),
        outcome_of(listing_from(locked, ADAS_SESSION).await),
        outcome_of(listing_from(unreadable, ADAS_SESSION).await),
    ];

    // Then
    assert_eq!(
        outcomes,
        vec![
            Outcome::Listed { providers: 0 },
            Outcome::Uninitialized,
            Outcome::Locked,
            Outcome::Error(Code::Internal),
        ]
    );
}

#[tokio::test]
async fn renaming_without_a_vault_yet_is_a_failed_precondition_that_says_a_passphrase_creates_one()
{
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .without_a_vault_yet();

    // When
    let renamed = rename_in(store, "github", "ada", "Ada — personal").await;

    // Then
    assert_eq!(
        renamed.map(|_| ()).map_err(|status| (
            status.code,
            status.message.contains("no credential vault exists"),
            status.message.contains("choosing a passphrase creates one")
        )),
        Err((Code::FailedPrecondition, true, true))
    );
}

#[tokio::test]
async fn removing_from_a_locked_vault_says_to_unlock_it_with_the_passphrase_rather_than_re_link() {
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .locked();

    // When
    let removed = removal_in(store, "github", "ada").await;

    // Then
    assert_eq!(
        removed.map(|_| ()).map_err(|status| (
            status.code,
            status.message.contains("unlock it with your passphrase"),
            status.message.contains("re-link")
        )),
        Err((Code::FailedPrecondition, true, false))
    );
}

#[tokio::test]
async fn a_store_that_cannot_be_read_is_an_error_carrying_the_reason() {
    // Given
    let store = an_account_store().unreadable("the vault file is truncated");

    // When
    let listing = listing_from(store, ADAS_SESSION).await;

    // Then
    assert_eq!(
        listing
            .map(|response| response.vault_locked)
            .map_err(|status| (
                status.code,
                status.message.contains("the vault file is truncated")
            )),
        Err((Code::Internal, true))
    );
}

#[tokio::test]
async fn a_session_token_the_store_does_not_know_is_refused_rather_than_served_an_empty_listing() {
    // Given
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));

    // When
    let listing = listing_from(store, "a-token-nobody-minted").await;

    // Then
    assert_eq!(
        listing
            .map(|response| response.providers.len())
            .map_err(|status| status.code),
        Err(Code::Unauthenticated)
    );
}

#[tokio::test]
async fn renaming_an_account_changes_its_label_and_leaves_its_identity_alone() {
    // Given
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));

    // When
    let renamed = rename_in(store, "github", "ada", "Ada — personal").await;

    // Then
    assert_eq!(
        renamed.map_err(|status| status.message).map(|response| {
            let account = response.account.unwrap();
            (account.provider, account.account_id, account.label)
        }),
        Ok((
            "github".to_string(),
            "ada".to_string(),
            "Ada — personal".to_string()
        ))
    );
}

#[tokio::test]
async fn renaming_an_account_that_is_not_linked_is_refused_as_not_found_naming_it() {
    // Given a vault that holds Ada's GitHub account and nothing else
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));

    // When a rename names an account that is not linked
    let renamed = rename_in(store, "github", "a-ghost", "Nobody").await;

    // Then it is refused as not found, and the message names the provider and the account
    assert_eq!(
        renamed.map(|_| ()).map_err(|status| (
            status.code,
            status.message.contains("github"),
            status.message.contains("a-ghost")
        )),
        Err((Code::NotFound, true, true))
    );
}

#[tokio::test]
async fn removing_an_account_leaves_every_other_one_in_place() {
    // Given
    let store = an_account_store()
        .holding(a_credential("github", "ada", "Ada at work"))
        .holding(a_credential("github", "bob", "Bob the bot"))
        .holding(a_credential("cloudflare", "zoe", "Zone admin"));

    // When
    let remaining = removal_in(store, "github", "bob").await;

    // Then
    assert_eq!(
        remaining.map_err(|status| status.message).map(|response| {
            grouping_of(&ListAccountsResponse {
                providers: response.providers,
                ..ListAccountsResponse::default()
            })
        }),
        Ok(vec![
            ("cloudflare".to_string(), vec!["zoe".to_string()]),
            ("github".to_string(), vec!["ada".to_string()]),
        ])
    );
}

/// The `sync_status` of the one account a listing's first (and only) provider group holds.
fn sole_sync_status_of(response: &ListAccountsResponse) -> SyncStatus {
    SyncStatus::try_from(response.providers[0].accounts[0].sync_status)
        .expect("a valid SyncStatus enum value")
}

#[tokio::test]
async fn an_account_with_no_sync_status_source_wired_reports_unspecified() {
    // Given — no `.with_sync_status(..)` call at all, which is every existing call site today
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));

    // When
    let listing = listing_from(store, ADAS_SESSION).await.unwrap();

    // Then
    assert_eq!(sole_sync_status_of(&listing), SyncStatus::Unspecified);
}

#[tokio::test]
async fn an_account_a_wired_source_reports_refused_shows_refused_in_listaccounts() {
    // Given
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));
    let sync_status =
        a_sync_status_source().reporting("github", "ada", AccountSyncSummary::Refused);
    let service = a_service_with_sync_status(store, sync_status);

    // When
    let listing = listing_from_service(service, ADAS_SESSION).await.unwrap();

    // Then
    assert_eq!(sole_sync_status_of(&listing), SyncStatus::Refused);
}

#[tokio::test]
async fn a_wired_sources_synced_status_maps_to_the_synced_wire_value() {
    // Given — pins the mapping is exhaustive across the whole severity range, not just refused
    let store = an_account_store().holding(a_credential("github", "ada", "Ada at work"));
    let sync_status = a_sync_status_source().reporting("github", "ada", AccountSyncSummary::Synced);
    let service = a_service_with_sync_status(store, sync_status);

    // When
    let listing = listing_from_service(service, ADAS_SESSION).await.unwrap();

    // Then
    assert_eq!(sole_sync_status_of(&listing), SyncStatus::Synced);
}

#[test]
fn the_registry_entry_names_the_service_a_client_addresses() {
    // Given
    let service = a_service(an_account_store());

    // When
    let entry = build_accounts_entry(std::sync::Arc::new(service));

    // Then
    assert_eq!(entry.name, "accounts.AccountsService");
}
