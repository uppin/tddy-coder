//! Opening a locked vault from a passphrase the operator typed into a prompt (`#vault-prompt` 3/5).
//!
//! Unlike [`SessionVaults::unlock`] it hands out **no unlock slot**: the prompt answered for an
//! operation, not a sign-in lineage, so nothing presents a key later. The vault stays open until it
//! goes idle or the daemon restarts, and what was waiting for it is sealed as on any open.

use super::{held, SessionVaults};
use crate::secret::SecretString;
use crate::vault::VaultError;

impl SessionVaults {
    /// Open `subject`'s vault with `passphrase`, seal what was waiting, and keep it open — minting
    /// no unlock slot. A wrong passphrase is [`VaultError::Locked`] and changes nothing.
    ///
    /// The Argon2 derivation runs before `transitions` is taken, as in [`Self::unlock`].
    pub fn open_from_prompt(
        &self,
        subject: &str,
        passphrase: &SecretString,
    ) -> Result<(), VaultError> {
        use crate::vault::CredentialStore;
        let vault = CredentialStore::open_with_passphrase_on(
            self.fs.clone(),
            &self.path_for(subject),
            passphrase,
            subject,
        )?;
        let _transition = held(&self.transitions);
        self.seal_pending(subject, &vault)?;
        self.register(subject, vault);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::api::{AccountId, ProviderId};
    use crate::record::{CredentialRecord, FIRST_VERSION};
    use crate::secret::SecretString;
    use crate::sessions::{SessionVaults, VaultState};
    use crate::vault::{CredentialStore, VaultError};

    const THE_OPERATOR: &str = "operator";
    const THE_PASSPHRASE: &str = "correct horse battery staple";
    const A_LATER_TOKEN: &str = "gho_from_a_later_login";

    fn a_github_record(token: &str) -> CredentialRecord {
        CredentialRecord {
            provider: ProviderId::new("github"),
            account: AccountId::new(THE_OPERATOR),
            label: "Work".to_string(),
            secret: SecretString::new(token),
            metadata: Default::default(),
            updated_at: 1,
            version: FIRST_VERSION,
        }
    }

    /// The operator's vault, created at a first login and then closed by a daemon restart.
    fn a_locked_vault_in(dir: &Path) {
        let before_restart = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir);
        before_restart
            .retain(THE_OPERATOR, a_github_record("gho_from_the_first_login"))
            .unwrap();
        before_restart
            .create(THE_OPERATOR, &SecretString::new(THE_PASSPHRASE))
            .unwrap();
    }

    fn the_unlock_slots_on_disk(dir: &Path) -> usize {
        CredentialStore::open_with_passphrase_on(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            &CredentialStore::path_in(dir, THE_OPERATOR),
            &SecretString::new(THE_PASSPHRASE),
            THE_OPERATOR,
        )
        .unwrap()
        .unlock_slot_ids()
        .unwrap()
        .len()
    }

    #[test]
    fn opening_from_a_prompt_mints_no_unlock_slot_and_seals_a_waiting_login() {
        // Given a restarted daemon whose operator's vault is locked, with a later login's token
        // waiting for it
        let dir = tempfile::tempdir().unwrap();
        a_locked_vault_in(dir.path());
        let slots_before = the_unlock_slots_on_disk(dir.path());
        let vaults = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir.path());
        vaults
            .retain(THE_OPERATOR, a_github_record(A_LATER_TOKEN))
            .unwrap();

        // When the operator answers a vault prompt with the passphrase
        let opened = vaults.open_from_prompt(THE_OPERATOR, &SecretString::new(THE_PASSPHRASE));

        // Then the vault is open with the waiting token sealed into it, and no slot was added
        let sealed = vaults
            .get(THE_OPERATOR)
            .and_then(|vault| {
                vault
                    .get(&ProviderId::new("github"), &AccountId::new(THE_OPERATOR))
                    .ok()?
            })
            .map(|record| record.secret.expose().to_string());
        assert_eq!(
            (
                opened,
                vaults.state(THE_OPERATOR),
                sealed,
                vaults.holds_pending(THE_OPERATOR),
                the_unlock_slots_on_disk(dir.path()),
            ),
            (
                Ok(()),
                VaultState::Open,
                Some(A_LATER_TOKEN.to_string()),
                false,
                slots_before,
            )
        );
    }

    #[test]
    fn a_wrong_passphrase_from_a_prompt_leaves_the_vault_locked_and_the_login_waiting() {
        // Given a restarted daemon whose operator's vault is locked, with a login waiting for it
        let dir = tempfile::tempdir().unwrap();
        a_locked_vault_in(dir.path());
        let vaults = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir.path());
        vaults
            .retain(THE_OPERATOR, a_github_record(A_LATER_TOKEN))
            .unwrap();

        // When the prompt is answered with a wrong passphrase
        let opened = vaults.open_from_prompt(
            THE_OPERATOR,
            &SecretString::new("incorrect horse battery staple"),
        );

        // Then nothing changed
        assert_eq!(
            (
                opened,
                vaults.state(THE_OPERATOR),
                vaults.holds_pending(THE_OPERATOR),
            ),
            (Err(VaultError::Locked), VaultState::Locked, true)
        );
    }
}
