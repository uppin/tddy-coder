//! The framing this process was given by its binary: what the toolcall relay speaks over its Unix
//! socket, at both ends.

use std::sync::OnceLock;

use tddy_stdio_contract::Framing;

static STDIO_FRAMING: OnceLock<Framing> = OnceLock::new();

/// A stdio framing was already installed in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StdioFramingAlreadyInstalled;

impl std::fmt::Display for StdioFramingAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a stdio framing is already installed in this process")
    }
}

impl std::error::Error for StdioFramingAlreadyInstalled {}

/// No binary has installed a stdio framing in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoStdioFraming;

impl std::fmt::Display for NoStdioFraming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "no stdio framing is installed in this process (the binary calls \
             install_stdio_framing at startup)"
        )
    }
}

impl std::error::Error for NoStdioFraming {}

/// Hand this process's stdio framing to the toolcall relay.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation —
/// this library names none. Until it is called, starting a listener or dispatching a request fails
/// with [`NoStdioFraming`].
pub fn install_stdio_framing(framing: Framing) -> Result<(), StdioFramingAlreadyInstalled> {
    STDIO_FRAMING
        .set(framing)
        .map_err(|_| StdioFramingAlreadyInstalled)
}

/// The installed framing.
pub fn stdio_framing() -> Result<Framing, NoStdioFraming> {
    STDIO_FRAMING.get().cloned().ok_or(NoStdioFraming)
}
