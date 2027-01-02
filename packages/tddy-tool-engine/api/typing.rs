//! Typing into a session's terminal: the terminal typed into, and the port that types.

use async_trait::async_trait;

/// The terminal a host types into: where its output stands, and a writer to its input.
#[async_trait]
pub trait TypingTerminal: Send + Sync {
    /// The terminal's output sequence point (`TextGrid::offset`): it moves whenever the
    /// application writes to its screen.
    async fn output_offset(&self) -> Result<u64, String>;
    /// Write `bytes` to the terminal's input as one write.
    async fn write(&self, bytes: Vec<u8>) -> Result<(), String>;
}

/// Types a message into a terminal as its agent's operator would. The program's wiring injects the
/// implementation.
#[async_trait]
pub trait TerminalTyping: Send + Sync {
    /// Type `text`, wait for its echo, press `submit_key`. `None`: nothing was waited on.
    async fn paste_and_submit(
        &self,
        terminal: &dyn TypingTerminal,
        text: &str,
        submit_key: &str,
        bracketed_paste: bool,
    ) -> Result<Option<bool>, String>;
}
