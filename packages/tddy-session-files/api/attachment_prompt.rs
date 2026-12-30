//! Where a session's attachments are named for its agent.

use std::path::Path;

/// Where a target session's attachments are copied, relative to its worktree on the target: beside
/// the rest of the session's `.tddy` files, and git-excluded as they are.
pub const TARGET_ATTACHMENTS_DIR: &str = ".tddy/attachments";

/// Where an agent reads a session's attachments.
#[derive(Debug, Clone, Copy)]
pub enum AttachmentHome<'a> {
    /// On this host, in the session directory: each by its absolute path there.
    SessionDir(&'a Path),
    /// On a target, copied into the worktree: each by [`TARGET_ATTACHMENTS_DIR`]`/<basename>`,
    /// relative to the directory the agent starts in.
    TargetWorktree,
}
