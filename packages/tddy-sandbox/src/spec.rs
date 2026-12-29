//! Spawning the confined process: beside the interface's spec.
//!
//! The spec itself (`SandboxSpec`) and the child-process handle (`SandboxHandle`) are the
//! interface's and the rules library's. The one spawn-time lookup that went through the
//! filesystem port — `short_ipc_socket_path_on`, the canonical per-user temp dir — moved to the
//! callers that ran it, over the pure rule [`SandboxSpec::short_ipc_socket_path`] names.

#[cfg(test)]
use crate::api::SandboxSpec;

#[cfg(test)]
mod tests {
    use super::SandboxSpec;

    /// Two UUIDv7 session ids minted in the same millisecond: their first ten characters — the
    /// timestamp — are the same, and only the random tail tells them apart.
    const FIRST_SESSION: &str = "01a1b24a-f0b0-7501-8699-f9dc1f9f0acc";
    const SECOND_SESSION: &str = "01a1b24a-f0b0-7a3c-b2d1-0c4e8f7a9b12";

    /// The temp dir the socket path lives under, as the lookup answers it. The name the pure
    /// function derives from a session id does not depend on the dir, only on the id and the
    /// daemon's pid, so a fixed dir serves every assertion here.
    fn a_temp_dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }

    /// The file name of `session_id`'s tool-IPC socket.
    fn socket_name_of(session_id: &str) -> String {
        SandboxSpec::short_ipc_socket_path(a_temp_dir, session_id)
            .file_name()
            .expect("a socket path names a file")
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn two_sessions_minted_in_the_same_millisecond_get_different_tool_ipc_sockets() {
        // Given two jails of this daemon, for sessions minted in the same millisecond

        // When
        let first = SandboxSpec::short_ipc_socket_path(a_temp_dir, FIRST_SESSION);
        let second = SandboxSpec::short_ipc_socket_path(a_temp_dir, SECOND_SESSION);

        // Then
        assert_ne!(first, second);
    }

    #[test]
    fn the_tool_ipc_socket_is_named_by_an_fnv64_of_the_whole_session_id_and_the_daemons_pid() {
        // Given
        // FNV-1a 64 of FIRST_SESSION, computed independently of the code under test.
        let fnv64_of_the_first_session = "69d37be2277167c1";

        // When
        let name = socket_name_of(FIRST_SESSION);

        // Then
        assert_eq!(
            name,
            format!(
                "tddy-{fnv64_of_the_first_session}-{}.sock",
                std::process::id()
            )
        );
    }

    #[test]
    fn the_tool_ipc_socket_of_a_long_session_id_still_fits_sun_len() {
        // Given — an id far longer than a UUID
        let long_session_id = "s".repeat(400);

        // When
        let socket = SandboxSpec::short_ipc_socket_path(a_temp_dir, &long_session_id);

        // Then — macOS caps `sun_path` at 104 bytes, its terminating NUL included. A bound, not an
        // exact length: the temp dir the path lives under differs per host.
        assert!(
            socket.as_os_str().len() < 104,
            "{} is {} bytes",
            socket.display(),
            socket.as_os_str().len()
        );
    }
}
