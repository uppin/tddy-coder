//! Where a session's attachments are named for its agent.

/// Where a target session's attachments are copied, relative to its worktree on the target: beside
/// the rest of the session's `.tddy` files, and git-excluded as they are.
pub const TARGET_ATTACHMENTS_DIR: &str = ".tddy/attachments";
