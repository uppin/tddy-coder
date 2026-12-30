//! How a session's processes are told where their GitHub token comes from.

/// The variable that tells a session's processes where their GitHub token comes from. Absent means
/// the session host (`TDDY_SOCKET`); a `local-gh:<github host>` value means the host's own `gh`.
pub const GITHUB_SOURCE_ENV: &str = "TDDY_GITHUB_SOURCE";
