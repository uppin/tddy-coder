//! The files of a headless coding-agent conversation, every disk reach through the `Fs` port.

pub mod headless_files;
mod port;

pub use port::FsHeadlessConversationFiles;
