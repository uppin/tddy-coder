//! `SessionVaults` passes the suite every `CredentialVaults` passes, the one that keeps the
//! in-memory double honest.

use std::path::Path;
use std::sync::Arc;

use tddy_credentials::SessionVaults;
use tddy_credentials_testing::contract_suite;

/// The vaults of a daemon keeping its files in `dir`.
fn a_daemon_over(dir: &Path) -> SessionVaults {
    SessionVaults::new(Arc::new(tddy_fs_testing::DiskFs), dir)
}

#[test]
fn a_first_login_waits_until_a_passphrase_creates_the_vault() {
    let dir = tempfile::tempdir().expect("a temporary directory");

    contract_suite::a_first_login_waits_until_a_passphrase_creates_the_vault(&a_daemon_over(
        dir.path(),
    ));
}

#[test]
fn a_locked_vault_opens_by_its_passphrase_alone() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    contract_suite::a_new_vault(&a_daemon_over(dir.path()));

    contract_suite::a_locked_vault_opens_by_its_passphrase_alone(&a_daemon_over(dir.path()));
}

#[test]
fn records_are_listed_by_provider_then_account() {
    let dir = tempfile::tempdir().expect("a temporary directory");

    contract_suite::records_are_listed_by_provider_then_account(&a_daemon_over(dir.path()));
}

#[test]
fn a_put_replaces_and_removing_what_is_not_held_is_ok() {
    let dir = tempfile::tempdir().expect("a temporary directory");

    contract_suite::a_put_replaces_and_removing_what_is_not_held_is_ok(&a_daemon_over(dir.path()));
}

#[test]
fn a_new_login_clears_a_recorded_rejection() {
    let dir = tempfile::tempdir().expect("a temporary directory");

    contract_suite::a_new_login_clears_a_recorded_rejection(&a_daemon_over(dir.path()));
}
