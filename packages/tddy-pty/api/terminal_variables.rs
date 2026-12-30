//! The terminal a PTY child is told it runs in.

/// The variables naming the terminal a PTY child runs in: the terminal this runtime emulates. A
/// process that draws on it at one remove — an agent on a target, behind a transport client — is
/// given the same names.
pub const TERMINAL_VARIABLES: [(&str, &str); 2] =
    [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
