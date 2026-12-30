//! A session's replayable transcript: what `tddy-coder` and the daemon record and replay.
//!
//! A library (`docs/dev/guides/flat-dependencies.md`): the codec of a file format, with every disk reach
//! through the `Fs` port it is handed, and no state between calls.

pub mod acp_replay;
pub mod convert_acp;
pub mod subagent_conversation_replay;
