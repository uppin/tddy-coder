//! Session id resolution for sandbox and remote MCP tool dispatch, from a lookup.
//!
//! The wire protocol between in-jail `tddy-sandbox-runner` and `tddy-tools --mcp` now speaks
//! `tddy-rpc`'s length-prefixed framing; what lives here is the one question both sides ask —
//! which session is this jail's own.

/// The session id for sandbox or remote MCP tool dispatch: the value `TDDY_SANDBOX_SESSION_ID`
/// names in `lookup`, else the one `TDDY_REMOTE_SESSION_ID` names, else empty.
///
/// Pure: the lookup answers an environment variable by name, and the caller decides where the
/// environment is read from (`std::env::var` in every caller today).
pub fn session_id_from(lookup: impl Fn(&str) -> Option<String>) -> String {
    lookup("TDDY_SANDBOX_SESSION_ID")
        .or_else(|| lookup("TDDY_REMOTE_SESSION_ID"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// An environment that answers only the variables its map holds, as a test fixture.
    fn a_lookup_of(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let vars: BTreeMap<String, String> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        move |name: &str| vars.get(name).cloned()
    }

    #[test]
    fn the_sandbox_session_id_wins_over_the_remote_one() {
        // Given an environment where both names are set
        let lookup = a_lookup_of(&[
            ("TDDY_SANDBOX_SESSION_ID", "sandbox-session"),
            ("TDDY_REMOTE_SESSION_ID", "remote-session"),
        ]);

        // When
        let session_id = session_id_from(lookup);

        // Then
        assert_eq!(session_id, "sandbox-session");
    }

    #[test]
    fn the_remote_session_id_answers_when_the_sandbox_one_is_absent() {
        // Given
        let lookup = a_lookup_of(&[("TDDY_REMOTE_SESSION_ID", "remote-session")]);

        // When
        let session_id = session_id_from(lookup);

        // Then
        assert_eq!(session_id, "remote-session");
    }

    #[test]
    fn with_neither_name_set_the_session_id_is_empty() {
        // Given an environment that holds neither name
        let lookup = a_lookup_of(&[]);

        // When
        let session_id = session_id_from(lookup);

        // Then
        assert_eq!(session_id, "");
    }
}
