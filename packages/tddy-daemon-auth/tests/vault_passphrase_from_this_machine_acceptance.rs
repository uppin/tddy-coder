//! Acceptance: a credential vault passphrase is accepted only from this daemon's machine
//! (`#vault-prompt` 1/5).
//!
//! A passphrase typed into a dashboard opened over the LAN crosses the network in plain http. So
//! `UnlockVault` and `ResetVault` refuse any caller that is not on this machine — Tddy Desktop's
//! in-process bridge, or a loopback connection no proxy relayed — and they refuse it **before**
//! anything is derived, before a throttle turn, and before a wrong passphrase is counted: a caller
//! elsewhere can neither guess nor make the operator wait.

mod support;

use std::net::SocketAddr;

use pretty_assertions::assert_eq;
use support::{a_daemon, A_NEW_PASSPHRASE, A_WRONG_PASSPHRASE, THE_LOGIN, THE_PASSPHRASE};
use tddy_github::FREE_WRONG_PASSPHRASES;
use tddy_rpc::{Code, RequestMetadata};

/// A request from a dashboard opened over the LAN.
fn from_the_lan() -> RequestMetadata {
    RequestMetadata::over_http_from(
        "192.168.1.20:51234"
            .parse::<SocketAddr>()
            .expect("an address"),
        false,
    )
}

/// A request from a dashboard opened at localhost on the daemon's host.
fn from_loopback() -> RequestMetadata {
    RequestMetadata::over_http_from(
        "127.0.0.1:51234".parse::<SocketAddr>().expect("an address"),
        false,
    )
}

#[tokio::test]
async fn unlock_vault_from_elsewhere_is_refused_and_counts_no_wrong_passphrase() {
    // Given an operator's vault, locked by a restart, and a fresh sign-in
    let daemon = a_daemon();
    daemon.running().sign_in_and_create_the_vault().await;
    let after_restart = daemon.running();
    let signed_in = after_restart.sign_in().await;

    // When more wrong passphrases than are free arrive from the LAN
    let mut refusals = Vec::new();
    for _ in 0..=FREE_WRONG_PASSPHRASES {
        refusals.push(
            after_restart
                .unlock_vault_from(
                    from_the_lan(),
                    &signed_in.session_token,
                    A_WRONG_PASSPHRASE,
                    false,
                )
                .await
                .map(|_| ())
                .map_err(|status| status.code),
        );
    }
    let still_locked = after_restart.vaults.get(THE_LOGIN).is_none();
    // ...and then the right one is typed on this machine
    let opened = after_restart
        .unlock_vault_from(
            from_loopback(),
            &signed_in.session_token,
            THE_PASSPHRASE,
            false,
        )
        .await
        .map(|_| ())
        .map_err(|status| status.code);

    // Then each LAN attempt was refused unread, none was counted, and the local one opens at once
    assert_eq!(
        (refusals, still_locked, opened),
        (
            vec![Err(Code::PermissionDenied); FREE_WRONG_PASSPHRASES as usize + 1],
            true,
            Ok(())
        )
    );
}

#[tokio::test]
async fn reset_vault_from_elsewhere_is_refused_and_sets_nothing_aside() {
    // Given an operator's vault, locked by a restart, and a fresh sign-in that may reset it
    let daemon = a_daemon();
    daemon.running().sign_in_and_create_the_vault().await;
    let before = daemon.vault_on_disk(THE_LOGIN);
    let after_restart = daemon.running();
    let signed_in = after_restart.sign_in().await;

    // When a reset arrives from the LAN
    let refused = after_restart
        .reset_vault_from(from_the_lan(), &signed_in.session_token, A_NEW_PASSPHRASE)
        .await
        .map(|_| ())
        .map_err(|status| status.code);

    // Then it is refused, and the vault on disk is untouched with nothing set aside beside it
    assert_eq!(
        (
            refused,
            daemon.vault_on_disk(THE_LOGIN),
            daemon.files_in_storage().len()
        ),
        (Err(Code::PermissionDenied), before, 1)
    );
}

#[tokio::test]
async fn unlock_vault_from_this_machine_opens_the_vault_as_before() {
    // Guard (passes before and after this change): the local paths are not narrowed.
    // Given an operator's vault, locked by a restart, and two fresh sign-ins
    let daemon = a_daemon();
    daemon.running().sign_in_and_create_the_vault().await;
    let over_loopback = daemon.running();
    let over_desktop = daemon.running();
    let first = over_loopback.sign_in().await;
    let second = over_desktop.sign_in().await;

    // When the passphrase is typed in a localhost dashboard, and in Tddy Desktop
    let from_localhost = over_loopback
        .unlock_vault_from(from_loopback(), &first.session_token, THE_PASSPHRASE, false)
        .await
        .map(|_| ())
        .map_err(|status| status.code);
    let from_desktop = over_desktop
        .unlock_vault_from(
            RequestMetadata::over(tddy_rpc::RequestTransport::InProcess),
            &second.session_token,
            THE_PASSPHRASE,
            false,
        )
        .await
        .map(|_| ())
        .map_err(|status| status.code);

    // Then both open the vault
    assert_eq!((from_localhost, from_desktop), (Ok(()), Ok(())));
}
