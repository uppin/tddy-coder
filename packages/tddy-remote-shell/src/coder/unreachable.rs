//! What a failed `coder ssh` said, as an [`UnreachableKind`](crate::UnreachableKind).
//!
//! 10.4k `coder ssh` failures in 51 h of the 2026-12-04 Desktop log were a handful of workspaces
//! that were stopped, signed out or on a mismatched CLI — and every caller treated each one like a
//! network blip worth retrying in seconds.

use crate::UnreachableKind;

/// Classify what the `coder` CLI printed when it exited without running the command.
#[must_use]
pub fn classify_coder_failure(cli_output: &str) -> UnreachableKind {
    let lower = cli_output.to_lowercase();
    if lower.contains("must be started") || lower.contains("is stopped") {
        UnreachableKind::WorkspaceStopped
    } else if lower.contains("session has expired")
        || lower.contains("signed out")
        || lower.contains("coder login")
    {
        UnreachableKind::AuthExpired
    } else if lower.contains("version mismatch") {
        UnreachableKind::VersionMismatch
    } else {
        UnreachableKind::Transport
    }
}

#[cfg(test)]
mod tests {
    use super::classify_coder_failure;
    use crate::UnreachableKind;

    #[test]
    fn a_workspace_that_must_be_started_is_classified_as_stopped() {
        // Given what `coder ssh` prints for a stopped workspace
        let printed = "Workspace \"mantasi/remote-dev\" is stopped.\nerror: workspace must be started; Run `coder start mantasi/remote-dev` to start it";

        // Then
        assert_eq!(
            classify_coder_failure(printed),
            UnreachableKind::WorkspaceStopped
        );
    }

    #[test]
    fn an_expired_coder_session_is_classified_as_auth_expired() {
        // Given
        let printed = "error: You are signed out or your session has expired. Try logging in using 'coder login'.";

        // Then
        assert_eq!(
            classify_coder_failure(printed),
            UnreachableKind::AuthExpired
        );
    }

    #[test]
    fn a_client_server_version_mismatch_is_classified_as_version_mismatch() {
        // Given
        let printed = "version mismatch: client v2.33.5, server v2.38.11";

        // Then
        assert_eq!(
            classify_coder_failure(printed),
            UnreachableKind::VersionMismatch
        );
    }

    #[test]
    fn an_unrecognised_failure_is_classified_as_transport() {
        // Given
        let printed = "dial tcp 10.4.66.10:443: connect: connection refused";

        // Then
        assert_eq!(classify_coder_failure(printed), UnreachableKind::Transport);
    }

    #[test]
    fn only_transport_is_not_terminal() {
        // Given every kind
        let kinds = [
            UnreachableKind::WorkspaceStopped,
            UnreachableKind::AuthExpired,
            UnreachableKind::VersionMismatch,
            UnreachableKind::Transport,
        ];

        // Then
        assert_eq!(
            kinds.map(UnreachableKind::is_terminal),
            [true, true, true, false]
        );
    }
}
