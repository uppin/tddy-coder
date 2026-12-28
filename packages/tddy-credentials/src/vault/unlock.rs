//! Unlock slots: the data key wrapped once per browser session lineage, under a key that lineage
//! holds and the file does not.

use std::path::Path;
use std::sync::Arc;

use super::crypto::{
    check_verifier, random_bytes, random_key, seal, unlock_aad, unlock_kek, unwrap_data_key,
};
use super::format::{read_vault_file_on, serialised, write_vault_file_on, UnlockSlot};
use super::{session, CredentialStore, SecretBytes, SessionVault, UnlockKey, VaultError};
use crate::kdf::to_hex;

/// How many browser session lineages may hold an unlock slot on one vault at once.
///
/// Sixteen is several browsers and devices per user with room for ones abandoned without a
/// logout; the least recently used is evicted past it, and that browser's next refresh after a
/// restart simply cannot reopen the vault — the same outcome as a lineage that never had a slot.
pub const MAX_UNLOCK_SLOTS: usize = 16;

impl CredentialStore {
    /// Open the vault at `path` through the unlock slot `unlock` names, without a login.
    ///
    /// For a session refresh after a daemon restart: the browser presents the [`UnlockKey`] it was
    /// handed. A slot that is gone (logged out, evicted) or a key that does not open it is
    /// [`VaultError::Locked`], and nothing is changed. So is an absent file — a refresh never
    /// creates a vault.
    ///
    /// `fs` is the filesystem port it goes through; the returned vault keeps writing through it.
    pub fn open_with_unlock_key_on(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        path: &Path,
        unlock: &UnlockKey,
    ) -> Result<SessionVault, VaultError> {
        let file = read_vault_file_on(fs.as_ref(), path)?.ok_or(VaultError::Locked)?;
        let data_key = open_slot_in(unlock, &file.unlock_slots)?;
        check_verifier(&file.verifier, &data_key)?;
        Ok(session(fs, path, unlock.subject(), data_key))
    }
}

/// Unwrap the data key from the slot among `slots` the presented unlock key names —
/// [`VaultError::Locked`] when the slot is gone or the key does not open it.
///
/// The key's bytes stay behind its own methods: they are borrowed here for the one derivation,
/// never copied out.
fn open_slot_in(unlock: &UnlockKey, slots: &[UnlockSlot]) -> Result<SecretBytes, VaultError> {
    let slot = slots
        .iter()
        .find(|slot| slot.id == unlock.slot_id())
        .ok_or(VaultError::Locked)?;
    let kek = unlock_kek(unlock.expose_key(), &slot.id, unlock.subject());
    unwrap_data_key(
        &kek,
        &slot.nonce,
        &slot.ciphertext,
        &unlock_aad(&slot.id, unlock.subject()),
    )
}

impl SessionVault {
    /// Wrap the data key in a fresh unlock slot and hand back the only key that opens it.
    ///
    /// The returned key is for one browser session lineage to hold and present at its refresh; it
    /// is not written anywhere by this crate. Past [`MAX_UNLOCK_SLOTS`], the least recently used
    /// slot is evicted.
    pub fn add_unlock_slot(&self) -> Result<UnlockKey, VaultError> {
        let _serialised = serialised();
        let mut file = self.load()?;
        let (slot, unlock) = self.new_unlock_slot(to_hex(&random_bytes::<16>()))?;
        file.unlock_slots.push(slot);
        let excess = file.unlock_slots.len().saturating_sub(MAX_UNLOCK_SLOTS);
        file.unlock_slots.drain(..excess);
        write_vault_file_on(self.fs.as_ref(), &self.path, &file)?;
        Ok(unlock)
    }

    /// Replace the wrap in the slot `presented` opens under a new key, and hand that key back; the
    /// presented one opens nothing afterwards. The slot becomes the most recently used.
    ///
    /// The presented key is proven against its slot **under the write lock**, in the same critical
    /// section as the replacement, so two refreshes presenting one key cannot both rotate it. A slot
    /// that is gone, or a key that no longer opens it, is [`VaultError::Locked`].
    pub fn rotate_unlock_slot(&self, presented: &UnlockKey) -> Result<UnlockKey, VaultError> {
        let _serialised = serialised();
        let mut file = self.load()?;
        // Proven here, against the file as it is under the lock — not trusted from an earlier open.
        open_slot_in(presented, &file.unlock_slots)?;
        let slot_id = presented.slot_id();
        file.unlock_slots.retain(|slot| slot.id != slot_id);
        let (slot, unlock) = self.new_unlock_slot(slot_id.to_string())?;
        file.unlock_slots.push(slot);
        write_vault_file_on(self.fs.as_ref(), &self.path, &file)?;
        Ok(unlock)
    }

    /// Remove slot `slot_id`. Removing one that is not there is `Ok`.
    pub fn remove_unlock_slot(&self, slot_id: &str) -> Result<(), VaultError> {
        let _serialised = serialised();
        let mut file = self.load()?;
        let before = file.unlock_slots.len();
        file.unlock_slots.retain(|slot| slot.id != slot_id);
        if file.unlock_slots.len() == before {
            return Ok(());
        }
        write_vault_file_on(self.fs.as_ref(), &self.path, &file)
    }

    /// The ids of the unlock slots this vault holds, least recently used first.
    pub fn unlock_slot_ids(&self) -> Result<Vec<String>, VaultError> {
        Ok(self
            .load()?
            .unlock_slots
            .into_iter()
            .map(|slot| slot.id)
            .collect())
    }

    fn new_unlock_slot(&self, id: String) -> Result<(UnlockSlot, UnlockKey), VaultError> {
        let key = random_key();
        let kek = unlock_kek(key.expose(), &id, &self.subject);
        let sealed = seal(
            &kek,
            self.data_key.expose(),
            &unlock_aad(&id, &self.subject),
        )?;
        Ok((
            UnlockSlot {
                id: id.clone(),
                nonce: sealed.nonce,
                ciphertext: sealed.ciphertext,
            },
            UnlockKey::new(self.subject.clone(), id, key),
        ))
    }
}
