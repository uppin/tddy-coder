//! The names the supervisor hands things over to the processes it starts by: environment variables
//! and `LISTEN_FDNAMES` entries.

/// The variable a managed service is told the supervisor's privileged socket in.
///
/// Set for a declared managed service after the service's own `env:` overlay, so `supervisor.yaml`
/// can neither set nor forge it; never set for a session or a sandbox. Its presence is how
/// `tddy-daemon` knows it was started by a supervisor.
pub const SUPERVISOR_SOCKET_ENV: &str = "TDDY_SUPERVISOR_SOCKET";

/// The variable a managed service that declares `serves_users: true` is told the path of
/// `users.yaml` in (`#agent-tools` 31/32): the supervisor→daemon handover of the mapping, beside
/// `LISTEN_FDNAMES`. Set after the service's `env:` overlay, like [`SUPERVISOR_SOCKET_ENV`], so
/// `supervisor.yaml` can neither set nor forge it. The daemon spells it again
/// (`tddy_daemon_kernel::users_file::USERS_FILE_ENV`); a test pins the two.
pub const USERS_FILE_ENV: &str = "TDDY_USERS_FILE";

/// `LISTEN_FDNAMES` entry of descriptor 3, the service's own socket.
pub const SERVICE_SOCKET_FD_NAME: &str = "connection";

/// Prefix of the `LISTEN_FDNAMES` entry of a mapped OS user's one daemon socket (`#agent-tools`
/// 31/32): `user.<os user>`, the only per-user name the supervisor hands over. Descriptor `3 + i`
/// is the one named by the `i`th entry; names are colon-separated, which is why `users.yaml`
/// refuses an OS user that is not one plain segment. The daemon spells it again
/// (`tddy_daemon_kernel::agent_tool_sockets::USER_SOCKET_FD_NAME_PREFIX`) and a test pins the two.
pub const USER_SOCKET_FD_NAME_PREFIX: &str = "user.";

/// The `LISTEN_FDNAMES` entry of `os_user`'s daemon socket.
pub fn user_socket_fd_name(os_user: &str) -> String {
    format!("{USER_SOCKET_FD_NAME_PREFIX}{os_user}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_users_one_daemon_socket_by_the_generic_prefix() {
        assert_eq!(
            (USER_SOCKET_FD_NAME_PREFIX, user_socket_fd_name("alice")),
            ("user.", "user.alice".to_string())
        );
    }
}
