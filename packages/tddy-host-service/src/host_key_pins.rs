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

use std::path::Path;

use tddy_service::proto::operator_prompts::HostKeyStanding;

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

/// The peers' pinned prompt keys, persisted.
pub struct HostKeyPins {
    _todo: (),
}

impl HostKeyPins {
    /// The pins kept under `tddy_data_dir`, read now if they exist.
    pub fn open(tddy_data_dir: impl AsRef<Path>) -> Self {
        let _ = tddy_data_dir.as_ref();
        todo!("TODO(peer-prompt-relay): load the pin file")
    }

    /// How `spki_der`, advertised by `peer` as `advertised_fingerprint`, stands against `peer`'s
    /// pin — pinning it on first sight.
    pub fn sight(
        &self,
        peer: &str,
        spki_der: &[u8],
        advertised_fingerprint: &str,
    ) -> HostKeyStanding {
        let _ = (peer, spki_der, advertised_fingerprint);
        todo!("TODO(peer-prompt-relay): pin on first sight, compare otherwise")
    }

    /// The operator's confirmation `step` (1, then 2) of `peer`'s changed key `fingerprint`.
    /// `Ok(true)` once step 2 pinned it.
    pub fn confirm_change(
        &self,
        peer: &str,
        fingerprint: &str,
        step: u32,
    ) -> Result<bool, PinRefusal> {
        let _ = (peer, fingerprint, step);
        todo!("TODO(peer-prompt-relay): two-step change confirmation")
    }

    /// The fingerprint pinned for `peer`, if any.
    pub fn pinned(&self, peer: &str) -> Option<String> {
        let _ = peer;
        todo!("TODO(peer-prompt-relay): the pinned fingerprint")
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::host_keypair::{FileHostKeypair, HostKeypair};

    const PEER: &str = "mantas-udoo-ros";

    #[test]
    fn pins_survive_a_restart_and_a_first_sighting_is_recorded() {
        // Given a peer's published prompt key, and its replacement after the peer regenerated it
        let keys = tempfile::tempdir().unwrap();
        let first = FileHostKeypair::new(keys.path().join("first"))
            .published()
            .unwrap();
        let second = FileHostKeypair::new(keys.path().join("second"))
            .published()
            .unwrap();
        let data = tempfile::tempdir().unwrap();

        // When this daemon sees the first key, restarts, and sees both
        let first_sighting =
            HostKeyPins::open(data.path()).sight(PEER, &first.spki_der, &first.fingerprint);
        let after_restart = HostKeyPins::open(data.path());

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
        let first = FileHostKeypair::new(keys.path().join("first"))
            .published()
            .unwrap();
        let second = FileHostKeypair::new(keys.path().join("second"))
            .published()
            .unwrap();
        let data = tempfile::tempdir().unwrap();
        let pins = HostKeyPins::open(data.path());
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
        let published = FileHostKeypair::new(keys.path()).published().unwrap();
        let data = tempfile::tempdir().unwrap();
        let pins = HostKeyPins::open(data.path());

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
