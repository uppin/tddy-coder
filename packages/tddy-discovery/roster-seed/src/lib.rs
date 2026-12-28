//! The roster seed codec: a session-agent roster handed to a spawned agent through one
//! environment variable, as the hex of its protobuf encoding.
//!
//! Generic over [`prost::Message`]: the codec encodes and decodes any roster message and names no
//! proto of its own, so this library depends on no interface crate. The `SessionAgentRoster`
//! wrappers that read the environment live in `tddy-discovery`, which re-exports them at their
//! old paths.

use prost::Message;

/// The variable the roster seed travels in.
pub const ROSTER_SEED_ENV: &str = "TDDY_SESSION_AGENT_ROSTER_SEED";

/// The env pair that hands `roster` to a spawned agent.
pub fn roster_seed_env<M: Message>(roster: &M) -> (String, String) {
    let hex = roster
        .encode_to_vec()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (ROSTER_SEED_ENV.to_string(), hex)
}

/// The roster a [`ROSTER_SEED_ENV`] value carries — the inverse of [`roster_seed_env`].
pub fn roster_seed_from_value<M: Message + Default>(value: &str) -> Result<M, String> {
    let bytes = decode_hex(value)
        .ok_or_else(|| format!("{ROSTER_SEED_ENV} is set but is not a hex-encoded roster"))?;
    M::decode(bytes.as_slice())
        .map_err(|e| format!("{ROSTER_SEED_ENV} is set but does not decode as a roster: {e}"))
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost::Message as _;

    /// The smallest message a round-trip can run over: one field, wired as a varint.
    #[derive(Clone, PartialEq, prost::Message)]
    struct ASeed {
        #[prost(uint64, tag = "1")]
        rev: u64,
    }

    #[test]
    fn a_roster_survives_the_trip_through_its_env_value() {
        let seed = ASeed { rev: 3 };
        let (key, value) = roster_seed_env(&seed);
        assert_eq!(key, ROSTER_SEED_ENV);
        assert_eq!(roster_seed_from_value(&value), Ok(seed));
    }

    #[test]
    fn a_value_that_is_hex_but_not_a_roster_is_refused_naming_the_variable() {
        let refusal = roster_seed_from_value::<ASeed>("ff").expect_err("0xff is not a seed");
        assert!(
            refusal.contains(ROSTER_SEED_ENV),
            "names the variable: {refusal}"
        );
    }

    #[test]
    fn a_value_that_is_not_hex_is_refused() {
        assert_eq!(decode_hex("zz"), None);
        assert_eq!(
            decode_hex("abc"),
            None,
            "an odd length cannot be whole bytes"
        );
    }
}
