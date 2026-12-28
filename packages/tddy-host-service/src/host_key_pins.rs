//! The prompt keys this daemon has seen its peers publish, pinned (`#vault-prompt` 4/5).
//!
//! The serving daemon encrypts a peer's answer under the key the peer published with its prompt.
//! A key it has not seen for that peer before is pinned (**first sight**); the pinned one
//! **matches**; a different one is a **change**, which blocks answering that peer until the operator
//! confirms it twice (`ConfirmPeerHostKey` step 1, then 2); a fingerprint that is not the key's own
//! is **mismatched** and never answerable. Pins are kept per peer `daemon_instance_id`, in one file
//! readable by its owner only (0600) under the tddy data directory, so they survive a restart.
//!
//! This makes a substitution visible, as the browser's pins did before; it does not authenticate
//! the peer cryptographically.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tddy_service_interface::proto::operator_prompts::HostKeyStanding;

/// The pin file, under the tddy data directory.
const PIN_FILE_NAME: &str = "peer_prompt_key_pins.json";

/// Owner-only, like the prompt key itself: fingerprints name keys, and a file another user can
/// write is a pin the operator never made.
const OWNER_ONLY_FILE: u32 = 0o600;

/// Why a confirmation of a changed key was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinRefusal {
    /// No change is waiting for that peer under that fingerprint.
    NoChangeWaiting,
    /// Step 2 before step 1, or a step other than 1 or 2.
    OutOfOrder,
    /// The pin file could not be written; nothing changed.
    Unwritable(String),
}

/// What the store answers peers' prompts under: one fingerprint per peer, plus the change the
/// operator has confirmed once and may now confirm again.
struct PinState {
    /// The pinned fingerprint per peer `daemon_instance_id`.
    pins: HashMap<String, String>,
    /// `peer -> fingerprint` the operator confirmed once (step 1), awaiting step 2. Kept in
    /// memory: a restart drops a half-done confirmation back to an unconfirmed change, which is
    /// the safe direction.
    confirmed_once: HashMap<String, String>,
}

/// The peers' pinned prompt keys, persisted.
pub struct HostKeyPins {
    path: PathBuf,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    state: Mutex<PinState>,
}

impl HostKeyPins {
    /// The pins kept under `tddy_data_dir`, read now if they exist.
    ///
    /// Reads only: a daemon whose operator never answers a peer's prompt writes no file.
    /// The pins kept under `tddy_data_dir` on `fs` — the seam the tests hold a memory
    /// filesystem behind.
    pub fn with_fs(tddy_data_dir: impl AsRef<Path>, fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        let path = tddy_data_dir.as_ref().join(PIN_FILE_NAME);
        let pins = fs
            .read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<HashMap<String, String>>(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            fs,
            state: Mutex::new(PinState {
                pins,
                confirmed_once: HashMap::new(),
            }),
        }
    }

    /// How `spki_der`, advertised by `peer` as `advertised_fingerprint`, stands against `peer`'s
    /// pin — pinning it on first sight.
    ///
    /// The standing is derived from the key bytes, never from the advertised string alone: a
    /// fingerprint that is not the key's own is mismatched and pins nothing.
    pub fn sight(
        &self,
        peer: &str,
        spki_der: &[u8],
        advertised_fingerprint: &str,
    ) -> HostKeyStanding {
        if crate::host_keypair::spki_fingerprint(spki_der) != advertised_fingerprint {
            return HostKeyStanding::Mismatched;
        }
        let mut state = self.state.lock().expect("pin state is not poisoned");
        match state.pins.get(peer) {
            None => {
                state
                    .pins
                    .insert(peer.to_string(), advertised_fingerprint.to_string());
                let stored = state.pins.clone();
                drop(state);
                // Kept in memory either way: a pin the disk refused still protects this session,
                // and the failure is loud so the missing restart-survival is not silent.
                if let Err(refusal) = self.store(stored) {
                    log::error!(
                        target: "tddy_daemon::host_key_pins",
                        "the peer key pins could not be kept: {refusal:?}"
                    );
                }
                HostKeyStanding::FirstSight
            }
            Some(pinned) if pinned == advertised_fingerprint => HostKeyStanding::Matches,
            Some(_) => HostKeyStanding::Changed,
        }
    }

    /// The operator's confirmation `step` (1, then 2) of `peer`'s changed key `fingerprint`.
    /// `Ok(true)` once step 2 pinned it.
    pub fn confirm_change(
        &self,
        peer: &str,
        fingerprint: &str,
        step: u32,
    ) -> Result<bool, PinRefusal> {
        if step != 1 && step != 2 {
            return Err(PinRefusal::OutOfOrder);
        }
        let mut state = self.state.lock().expect("pin state is not poisoned");
        if step == 1 {
            // A confirmation opens only on a change that is actually waiting: the pinned key
            // exists and is not this one.
            match state.pins.get(peer) {
                Some(pinned) if pinned != fingerprint => {
                    state
                        .confirmed_once
                        .insert(peer.to_string(), fingerprint.to_string());
                    Ok(false)
                }
                _ => Err(PinRefusal::NoChangeWaiting),
            }
        } else {
            match state.confirmed_once.get(peer) {
                Some(waiting) if waiting == fingerprint => {
                    state.pins.insert(peer.to_string(), fingerprint.to_string());
                    state.confirmed_once.remove(peer);
                    let stored = state.pins.clone();
                    drop(state);
                    self.store(stored).map(|()| true)
                }
                _ => Err(PinRefusal::OutOfOrder),
            }
        }
    }

    /// The fingerprint pinned for `peer`, if any.
    pub fn pinned(&self, peer: &str) -> Option<String> {
        self.state
            .lock()
            .expect("pin state is not poisoned")
            .pins
            .get(peer)
            .cloned()
    }

    /// Persist `pins` for the next restart: atomically, so a crash mid-write never leaves a
    /// truncated pin file behind, and owner-only from the first byte.
    fn store(&self, pins: HashMap<String, String>) -> Result<(), PinRefusal> {
        let text = serde_json::to_string(&pins).map_err(|e| {
            PinRefusal::Unwritable(format!("the peer key pins do not serialize: {e}"))
        })?;
        self.fs
            .write_atomic(&self.path, text.as_bytes(), Some(OWNER_ONLY_FILE))
            .map_err(|e| {
                PinRefusal::Unwritable(format!("the peer key pins could not be written: {e}"))
            })
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::host_keypair::{FileHostKeypair, HostKeypair};

    const PEER: &str = "mantas-udoo-ros";

    /// The pins on a memory filesystem standing in for the tddy data dir: `with_fs` reads what
    /// an earlier `HostKeyPins` on the same filesystem wrote, the way a restart reads the disk.
    fn pins_on(fs: &Arc<dyn tddy_fs_testing::Fs>) -> HostKeyPins {
        HostKeyPins::with_fs("tddy-data", Arc::clone(fs))
    }

    #[test]
    fn pins_survive_a_restart_and_a_first_sighting_is_recorded() {
        // Given a peer's published prompt key, and its replacement after the peer regenerated it
        let keys = tempfile::tempdir().unwrap();
        let first = FileHostKeypair::with_fs(keys.path().join("first"), tddy_fs_testing::disk_fs())
            .published()
            .unwrap();
        let second =
            FileHostKeypair::with_fs(keys.path().join("second"), tddy_fs_testing::disk_fs())
                .published()
                .unwrap();
        let fs: Arc<dyn tddy_fs_testing::Fs> = Arc::new(tddy_fs_testing::MemFs::new());

        // When this daemon sees the first key, restarts, and sees both
        let first_sighting = pins_on(&fs).sight(PEER, &first.spki_der, &first.fingerprint);
        let after_restart = pins_on(&fs);

        // Then the first sighting was pinned and outlived the restart: the same key matches, the
        // other is a change, and the pin is still the first key
        assert_eq!(
            (
                first_sighting,
                after_restart.sight(PEER, &first.spki_der, &first.fingerprint),
                after_restart.sight(PEER, &second.spki_der, &second.fingerprint),
                after_restart.pinned(PEER),
            ),
            (
                HostKeyStanding::FirstSight,
                HostKeyStanding::Matches,
                HostKeyStanding::Changed,
                Some(first.fingerprint.clone()),
            )
        );
    }

    #[test]
    fn a_change_is_pinned_only_by_both_confirmations_in_order() {
        let keys = tempfile::tempdir().unwrap();
        let first = FileHostKeypair::with_fs(keys.path().join("first"), tddy_fs_testing::disk_fs())
            .published()
            .unwrap();
        let second =
            FileHostKeypair::with_fs(keys.path().join("second"), tddy_fs_testing::disk_fs())
                .published()
                .unwrap();
        let fs: Arc<dyn tddy_fs_testing::Fs> = Arc::new(tddy_fs_testing::MemFs::new());
        let pins = pins_on(&fs);
        pins.sight(PEER, &first.spki_der, &first.fingerprint);
        pins.sight(PEER, &second.spki_der, &second.fingerprint);

        let out_of_order = pins.confirm_change(PEER, &second.fingerprint, 2);
        let step_one = pins.confirm_change(PEER, &second.fingerprint, 1);
        let pinned_after_one = pins.pinned(PEER);
        let step_two = pins.confirm_change(PEER, &second.fingerprint, 2);

        assert_eq!(
            (
                out_of_order,
                step_one,
                pinned_after_one,
                step_two,
                pins.pinned(PEER)
            ),
            (
                Err(PinRefusal::OutOfOrder),
                Ok(false),
                Some(first.fingerprint.clone()),
                Ok(true),
                Some(second.fingerprint.clone()),
            )
        );
    }

    #[test]
    fn a_fingerprint_that_is_not_the_keys_own_is_mismatched_and_pins_nothing() {
        let keys = tempfile::tempdir().unwrap();
        let published = FileHostKeypair::with_fs(keys.path(), tddy_fs_testing::disk_fs())
            .published()
            .unwrap();
        let fs: Arc<dyn tddy_fs_testing::Fs> = Arc::new(tddy_fs_testing::MemFs::new());
        let pins = pins_on(&fs);

        assert_eq!(
            (
                pins.sight(
                    PEER,
                    &published.spki_der,
                    "SHA256:not-this-keys-fingerprint"
                ),
                pins.pinned(PEER),
            ),
            (HostKeyStanding::Mismatched, None)
        );
    }
}
