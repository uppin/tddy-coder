//! The credential-vault half of the auth service: retaining a login's GitHub token, reopening
//! the vault at a refresh, removing a lineage's slot at logout, and serving `UnlockVault` /
//! `ResetVault`. Split out of `auth_service.rs` so the session-token half and the vault half can
//! each be read on their own; the public surface is unchanged and re-exported from there.

use std::sync::Arc;

use tddy_credentials_api::api::{
    AccountId, CredentialRecord, CredentialVaultPorts, CredentialVaults, ProviderId, SecretString,
    ThrottleStopped, Throttled, UnlockKey, VaultError, VaultState, FIRST_VERSION,
    MAX_PASSPHRASE_CHARS, MIN_PASSPHRASE_CHARS,
};
use tddy_rpc::{require_this_machine, Code, RequestMetadata, Status};
use tddy_service_interface::proto::auth::{
    LogoutRequest, ResetVaultRequest, ResetVaultResponse, UnlockVaultRequest, UnlockVaultResponse,
    VaultState as ProtoVaultState,
};

/// The shared throttle stopped: its key derivations are over because the daemon is shutting down.
fn stopped_to_status(_: ThrottleStopped) -> Status {
    Status::internal("the credential vault's key derivations have stopped")
}

/// A backoff still owed, as the RPC refusal naming the wait.
fn throttled_to_status(login: &str, throttled: Throttled) -> Status {
    Status {
        code: Code::ResourceExhausted,
        message: format!(
            "too many wrong passphrases for the credential vault of '{login}'; retry after {} s",
            throttled.whole_seconds()
        ),
    }
}

/// Run a vault operation that derives a key from a passphrase on tokio's blocking pool.
async fn derive_off_the_executor<T: Send + 'static>(
    derive: impl FnOnce() -> Result<T, VaultError> + Send + 'static,
) -> Result<Result<T, VaultError>, Status> {
    tokio::task::spawn_blocking(derive).await.map_err(|e| {
        log::error!(
            target: "tddy_github::auth_service",
            "a credential vault key derivation did not finish: {e}"
        );
        Status::internal("the credential vault operation did not finish")
    })
}

use super::{AuthServiceImpl, GITHUB_PROVIDER};
use crate::provider::{GitHubOAuthProvider, GitHubUser};
use crate::session_token_v2::TokenKind;

impl<P: GitHubOAuthProvider> AuthServiceImpl<P> {
    /// The vaults this service keeps operators' credentials in — `None` when it keeps none (no
    /// `auth_storage`).
    ///
    /// A stub provider's logins get a vault too, so a local daemon can hold provider accounts; only
    /// their GitHub token is never retained, being synthetic and different on every exchange (D12).
    pub(super) fn vaults(&self) -> Option<&dyn CredentialVaults> {
        self.credential_vaults.as_ref().map(|ports| &*ports.vaults)
    }

    /// Where `login`'s vault stands, as a response reports it.
    pub(super) fn vault_state_of(&self, login: &str) -> ProtoVaultState {
        self.vaults().map_or(ProtoVaultState::None, |vaults| {
            to_proto_state(vaults.state(login))
        })
    }

    /// What GitHub last answered when it rejected `login`'s retained token, if anything.
    pub(super) fn github_rejection_of(&self, login: &str) -> Option<String> {
        self.vaults()
            .and_then(|vaults| vaults.github_rejection(login))
    }

    /// Retain this login's GitHub token, and say where the operator's vault stands — with the
    /// signing-in lineage's unlock key in its wire form when the vault is open, `""` otherwise.
    ///
    /// Open: the token is sealed and the lineage is handed an unlock slot, with no prompt. Closed
    /// (`Locked` after a restart, `Uninitialized` before the first passphrase): the token is held
    /// in memory for the vault, and the state tells the client to prompt. Either way the login is
    /// **reported**, never silently half-done: a session minted while its token cannot be read
    /// says so. A write that fails is still a failed login — the operator would otherwise appear
    /// signed in while every GitHub-backed read reported itself unavailable.
    pub(super) fn retain_the_login_credential(
        &self,
        user: &GitHubUser,
        access_token: &str,
    ) -> Result<(ProtoVaultState, String), Status> {
        let Some(vaults) = self.vaults() else {
            return Ok((ProtoVaultState::None, String::new()));
        };
        let login = &user.login;
        let retained = if self.provider.issues_usable_access_token() {
            vaults
                .retain(login, github_record(user, access_token)?)
                .map_err(|e| refused_by_the_vault(login, "retain the GitHub access token", e))?
        } else {
            vaults
                .sign_in_without_credential(login)
                .map_err(|e| refused_by_the_vault(login, "note the sign-in", e))?
        };
        if retained.state != VaultState::Open {
            if let Some(unlock) = self.open_without_passphrase(vaults, login) {
                return Ok((ProtoVaultState::Open, unlock.to_wire()));
            }
            log::info!(
                target: "tddy_github::auth_service",
                "the credential vault of '{login}' is {:?} on this daemon; its sign-in is held in \
                 memory until the vault is unlocked",
                retained.state
            );
        }
        Ok((
            to_proto_state(retained.state),
            retained
                .unlock_key
                .map(|unlock| unlock.to_wire())
                .unwrap_or_default(),
        ))
    }

    /// Reopen the refreshing user's vault through the unlock key their lineage presented, and
    /// return the rotated key with the vault's state.
    ///
    /// `""` is returned only when no key was presented, or the presented one can never open this
    /// user's vault again: another user's, malformed, or [`VaultError::Locked`] — its slot was
    /// rotated, removed or evicted. Any other failure (the file could not be read, say) says
    /// nothing about the key, so the presented key is handed back **unrotated**: an empty one
    /// would make the browser throw away its only way back into the vault over a passing I/O error.
    ///
    /// Never fails the refresh. The session token and the vault are separate things: refusing
    /// the refresh would sign the operator out of everything for a credential-store problem.
    /// Every key that does not reopen the vault is logged, and the state says what opens it now.
    pub(super) fn reopen_the_vault(
        &self,
        login: &str,
        presented: &str,
    ) -> (String, ProtoVaultState) {
        let Some(vaults) = self.vaults() else {
            return (String::new(), ProtoVaultState::None);
        };
        let (unlock_key, state) = self.reopen_with_the_presented_key(vaults, login, presented);
        if state == ProtoVaultState::Open {
            return (unlock_key, state);
        }
        match self.open_without_passphrase(vaults, login) {
            Some(unlock) => (unlock.to_wire(), ProtoVaultState::Open),
            None => (unlock_key, state),
        }
    }

    /// [`Self::reopen_the_vault`] through the presented key alone.
    fn reopen_with_the_presented_key(
        &self,
        vaults: &dyn CredentialVaults,
        login: &str,
        presented: &str,
    ) -> (String, ProtoVaultState) {
        if presented.is_empty() {
            return (String::new(), to_proto_state(vaults.state(login)));
        }
        let reopened = UnlockKey::from_wire(presented)
            .filter(|unlock| unlock.subject() == login)
            .ok_or(VaultError::Locked)
            .and_then(|unlock| vaults.reopen(&unlock));
        match reopened {
            Ok(rotated) => (rotated.to_wire(), ProtoVaultState::Open),
            Err(VaultError::Locked) => {
                log::warn!(
                    target: "tddy_github::auth_service",
                    "the vault unlock key presented at session refresh for login '{login}' opens \
                     no slot of its credential vault; it stays as it is until its passphrase is \
                     given"
                );
                (String::new(), to_proto_state(vaults.state(login)))
            }
            Err(e) => {
                log::error!(
                    target: "tddy_github::auth_service",
                    "could not reopen the credential vault of '{login}' at session refresh ({e}); \
                     handing the presented unlock key back unrotated"
                );
                (presented.to_string(), to_proto_state(vaults.state(login)))
            }
        }
    }

    /// The development exclusion (`github.dev_vault_without_passphrase`): open `login`'s closed
    /// vault under the empty passphrase, creating it first when there is none, and hand back the
    /// lineage's unlock key. `None` leaves the vault as it was — the exclusion is off, or the vault
    /// is open already, or it was created under a real passphrase, which the empty one never opens
    /// and this never resets.
    ///
    /// Creating needs a fresh sign-in ([`CredentialVaults::create`]). A stub login proves nothing
    /// either way, so one is noted here first — exactly what a stub sign-in notes — which is what
    /// lets a session that only refreshed get its vault without signing in again. The key
    /// derivation runs on the calling task: one Argon2id derivation, only on a closed vault, only on
    /// a stub daemon.
    fn open_without_passphrase(
        &self,
        vaults: &dyn CredentialVaults,
        login: &str,
    ) -> Option<UnlockKey> {
        if !self.vaults_without_passphrase {
            return None;
        }
        if self.provider.issues_usable_access_token() {
            log::error!(
                target: "tddy_github::auth_service",
                "vaults without a passphrase are configured for a provider whose GitHub tokens are \
                 real; the vault of '{login}' is left closed"
            );
            return None;
        }
        let empty = SecretString::new("");
        let opened = match vaults.state(login) {
            VaultState::Open => return None,
            VaultState::Uninitialized => vaults
                .sign_in_without_credential(login)
                .and_then(|_| vaults.create(login, &empty)),
            VaultState::Locked => vaults.unlock(login, &empty),
        };
        match opened {
            Ok(unlock) => Some(unlock),
            Err(VaultError::Locked) => {
                log::warn!(
                    target: "tddy_github::auth_service",
                    "the credential vault of '{login}' was created under a passphrase; it stays \
                     locked until that passphrase is given"
                );
                None
            }
            Err(e) => {
                log::error!(
                    target: "tddy_github::auth_service",
                    "could not open the credential vault of '{login}' without a passphrase: {e}"
                );
                None
            }
        }
    }

    /// The GitHub login an access token was minted for — `unauthenticated` for anything else.
    pub(super) async fn caller_login(&self, session_token: &str) -> Result<String, Status> {
        let Some(ref signing) = self.signing else {
            return Err(Status::failed_precondition(
                "session token signing is not configured",
            ));
        };
        let claims = signing
            .authority
            .verify(session_token)
            .await
            .map_err(|e| Status::unauthenticated(e.to_string()))?;
        if claims.kind != TokenKind::Access {
            return Err(Status::unauthenticated(
                "session token: not an access token",
            ));
        }
        Ok(claims.login)
    }

    /// The vaults an unlock or a reset acts on, or why there is nothing to act on.
    pub(super) fn vaults_to_unlock(&self) -> Result<CredentialVaultPorts, Status> {
        self.credential_vaults.clone().ok_or_else(|| {
            Status::failed_precondition("this daemon keeps no credential vault for this login")
        })
    }

    /// `UnlockVault`: open the caller's vault with its passphrase, or create it under a first one.
    ///
    /// A plaintext passphrase crosses the network when the dashboard is opened over the LAN, so a
    /// caller that is not on this machine is refused before anything is derived, before a
    /// throttle turn, and before a wrong passphrase is counted.
    pub(super) async fn unlock_the_vault(
        &self,
        req: UnlockVaultRequest,
        caller: &RequestMetadata,
    ) -> Result<UnlockVaultResponse, Status> {
        require_this_machine(caller, "a credential vault passphrase")?;
        let passphrase = SecretString::new(req.passphrase);
        let login = self.caller_login(&req.session_token).await?;
        let ports = self.vaults_to_unlock()?;
        check_passphrase_length(&passphrase)?;
        if req.create {
            check_new_passphrase(&passphrase)?;
        }
        let _turn = ports
            .unlock_throttle
            .turn()
            .await
            .map_err(stopped_to_status)?;
        ports
            .unlock_throttle
            .allow(&login)
            .map_err(|throttled| throttled_to_status(&login, throttled))?;
        let vaults = Arc::clone(&ports.vaults);
        let (create, subject) = (req.create, login.clone());
        let opened = derive_off_the_executor(move || {
            if create {
                vaults.create(&subject, &passphrase)
            } else {
                vaults.unlock(&subject, &passphrase)
            }
        })
        .await?;
        ports
            .unlock_throttle
            .record_outcome(&login, opened.as_ref().map(|_| ()));
        let unlock =
            opened.map_err(|e| refused_by_the_vault(&login, "open the credential vault", e))?;
        Ok(UnlockVaultResponse {
            vault_state: ProtoVaultState::Open as i32,
            vault_unlock_key: unlock.to_wire(),
        })
    }

    /// `ResetVault`: set the caller's vault aside and create a fresh one under a new passphrase.
    ///
    /// Like [`Self::unlock_the_vault`], refused for a caller that is not on this machine before
    /// anything is derived: a reset from elsewhere sets nothing aside.
    pub(super) async fn reset_the_vault(
        &self,
        req: ResetVaultRequest,
        caller: &RequestMetadata,
    ) -> Result<ResetVaultResponse, Status> {
        require_this_machine(caller, "a credential vault passphrase")?;
        let new_passphrase = SecretString::new(req.new_passphrase);
        let login = self.caller_login(&req.session_token).await?;
        let ports = self.vaults_to_unlock()?;
        check_passphrase_length(&new_passphrase)?;
        check_new_passphrase(&new_passphrase)?;
        let _turn = ports
            .unlock_throttle
            .turn()
            .await
            .map_err(stopped_to_status)?;
        let vaults = Arc::clone(&ports.vaults);
        let subject = login.clone();
        let reset = derive_off_the_executor(move || vaults.reset(&subject, &new_passphrase))
            .await?
            .map_err(|e| refused_by_the_vault(&login, "reset the credential vault", e))?;
        if let Some(ref aside) = reset.set_aside {
            log::warn!(
                target: "tddy_github::auth_service",
                "the credential vault of '{login}' was reset; the old one is kept at {}",
                aside.display()
            );
        }
        Ok(ResetVaultResponse {
            vault_state: ProtoVaultState::Open as i32,
            vault_unlock_key: reset.unlock_key.to_wire(),
        })
    }

    /// What a logout does to the vault: remove the signing-out lineage's unlock slot — or, for a
    /// lineage that never opened the vault, drop the GitHub token its login left waiting for it.
    pub(super) async fn forget_the_lineage(&self, req: &LogoutRequest) {
        // Signed session tokens are stateless — logout is client-side (the client discards its
        // token). What the daemon does hold is this lineage's unlock slot in the vault, and that
        // is removed. The key itself proves the lineage, so an expired access token does not keep
        // the slot alive.
        let Some(vaults) = self.vaults() else {
            return;
        };
        match UnlockKey::from_wire(&req.vault_unlock_key) {
            Some(unlock) => {
                if let Err(e) = vaults.forget(&unlock) {
                    log::warn!(
                        target: "tddy_github::auth_service",
                        "logout of '{}' left its vault unlock slot in place: {e}",
                        unlock.subject()
                    );
                }
            }
            // No key: the vault was closed when this lineage signed in, so its login's live token
            // may still be waiting in memory. The access token says whose; without a valid one
            // there is nobody to drop it for, and it waits for the next unlock or restart.
            None => match self.caller_login(&req.session_token).await {
                Ok(login) => vaults.discard_pending(&login),
                Err(e) => log::debug!(
                    target: "tddy_github::auth_service",
                    "logout presented no unlock key and no valid access token ({}); nothing \
                     waiting for a vault is dropped",
                    e.message()
                ),
            },
        }
    }
}

/// A passphrase short enough to be worth deriving a key from: no person types more than
/// [`MAX_PASSPHRASE_CHARS`], and nobody gets to make the daemon hash a megabyte per guess.
fn check_passphrase_length(passphrase: &SecretString) -> Result<(), Status> {
    if passphrase.expose().chars().count() > MAX_PASSPHRASE_CHARS {
        return Err(Status::invalid_argument(format!(
            "a credential vault passphrase is at most {MAX_PASSPHRASE_CHARS} characters"
        )));
    }
    Ok(())
}

/// A passphrase a vault may be created under — long enough that Argon2id's cost means something.
fn check_new_passphrase(passphrase: &SecretString) -> Result<(), Status> {
    if passphrase.expose().chars().count() < MIN_PASSPHRASE_CHARS {
        return Err(Status::invalid_argument(format!(
            "a credential vault passphrase is at least {MIN_PASSPHRASE_CHARS} characters"
        )));
    }
    Ok(())
}

fn to_proto_state(state: VaultState) -> ProtoVaultState {
    match state {
        VaultState::Open => ProtoVaultState::Open,
        VaultState::Locked => ProtoVaultState::Locked,
        VaultState::Uninitialized => ProtoVaultState::Uninitialized,
    }
}

/// What a login's GitHub token is sealed as. The GitHub login is both the vault's subject and
/// the account, until a second GitHub account per user exists (`#keyring` 8/9).
///
/// A clock before the Unix epoch is refused rather than recorded as `0`: `updated_at` is what the
/// Accounts screen (`#keyring` 4/9) orders and ages records by, and a silent zero would present a
/// fresh credential as the oldest one held.
fn github_record(user: &GitHubUser, access_token: &str) -> Result<CredentialRecord, Status> {
    let updated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| {
            log::error!(
                target: "tddy_github::auth_service",
                "the daemon's clock reads before the Unix epoch ({e}); not retaining a GitHub token \
                 with no valid timestamp"
            );
            Status::internal("the daemon's clock is wrong; cannot retain the GitHub access token")
        })?
        .as_secs();
    Ok(CredentialRecord {
        provider: ProviderId::new(GITHUB_PROVIDER),
        account: AccountId::new(&user.login),
        label: if user.name.is_empty() {
            user.login.clone()
        } else {
            user.name.clone()
        },
        secret: SecretString::new(access_token),
        metadata: [
            (GITHUB_ID_METADATA.to_string(), user.id.to_string()),
            (AVATAR_URL_METADATA.to_string(), user.avatar_url.clone()),
        ]
        .into(),
        updated_at,
        version: FIRST_VERSION,
    })
}

/// The metadata key a GitHub record carries its numeric user id under.
pub const GITHUB_ID_METADATA: &str = "github_id";
/// The metadata key a GitHub record carries its avatar URL under.
pub const AVATAR_URL_METADATA: &str = "avatar_url";

/// The status a vault operation's refusal is reported with. `doing` names the operation, as the
/// client's message does: "could not {doing} for login '…'".
///
/// Only `Io` names server-side detail — the path it could not write, the OS error behind it — so
/// that one goes to the daemon log and the client is told only *what* failed and for which login.
/// Every other refusal is told as it is, because the operator's remedy depends on which it was:
/// `Locked` is a passphrase to retry, `FormatMismatch` is an upgrade.
fn refused_by_the_vault(login: &str, doing: &str, error: VaultError) -> Status {
    match error {
        VaultError::Io(detail) => {
            log::error!(
                target: "tddy_github::auth_service",
                "could not {doing} for login '{login}': {detail}"
            );
            Status::internal(format!("could not {doing} for login '{login}'"))
        }
        refusal => {
            log::warn!(
                target: "tddy_github::auth_service",
                "the credential vault refused to {doing} for '{login}': {refusal}"
            );
            Status::failed_precondition(refusal.to_string())
        }
    }
}
