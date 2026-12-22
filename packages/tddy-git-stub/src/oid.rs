//! Object ids: sha1 over `"<kind> <len>\0<body>"`, exactly git's.

use sha1::{Digest, Sha1};
use std::fmt;

use crate::fail::{Fail, R};

/// Length of a full hex object id.
pub const HEX_LEN: usize = 40;

/// A sha1 object id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Oid(pub [u8; 20]);

impl Oid {
    /// The all-zero id git uses for "no object".
    pub const NULL: Oid = Oid([0; 20]);

    pub fn from_hex(hex_text: &str) -> Option<Oid> {
        if hex_text.len() != HEX_LEN {
            return None;
        }
        let bytes = hex::decode(hex_text).ok()?;
        let mut raw = [0u8; 20];
        raw.copy_from_slice(&bytes);
        Some(Oid(raw))
    }

    pub fn from_bytes(bytes: &[u8]) -> R<Oid> {
        let raw: [u8; 20] = bytes
            .try_into()
            .map_err(|_| Fail::fatal("corrupt object id"))?;
        Ok(Oid(raw))
    }

    pub fn hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn is_null(&self) -> bool {
        *self == Oid::NULL
    }

    /// The id of an object of `kind` with `body`.
    pub fn of_object(kind: &str, body: &[u8]) -> Oid {
        let mut hasher = Sha1::new();
        hasher.update(format!("{kind} {}\0", body.len()).as_bytes());
        hasher.update(body);
        Oid(hasher.finalize().into())
    }
}

impl fmt::Display for Oid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.hex())
    }
}

impl fmt::Debug for Oid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Oid({})", self.hex())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_blob_has_gits_well_known_id() {
        // Given / When
        let oid = Oid::of_object("blob", b"");
        // Then
        assert_eq!(oid.hex(), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    }

    #[test]
    fn a_hex_id_round_trips() {
        // Given
        let text = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";
        // When
        let oid = Oid::from_hex(text).unwrap();
        // Then
        assert_eq!(oid.hex(), text);
        assert_eq!(Oid::from_hex("e69d"), None);
    }
}
