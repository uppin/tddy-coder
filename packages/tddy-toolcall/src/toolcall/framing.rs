//! The framing this process was given by its binary: what the toolcall relay speaks over its Unix
//! socket, at both ends.

use tddy_stdio_contract::{Framing, FramingSlot};
pub use tddy_stdio_contract::{NoStdioFraming, StdioFramingAlreadyInstalled};

static STDIO_FRAMING: FramingSlot = FramingSlot::new();

/// Hand this process's stdio framing to the toolcall relay.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation —
/// this library names none. Until it is called, starting a listener or dispatching a request fails
/// with [`NoStdioFraming`].
pub fn install_stdio_framing(framing: Framing) -> Result<(), StdioFramingAlreadyInstalled> {
    STDIO_FRAMING.install(framing)
}

/// The installed framing.
pub fn stdio_framing() -> Result<Framing, NoStdioFraming> {
    STDIO_FRAMING.get()
}
