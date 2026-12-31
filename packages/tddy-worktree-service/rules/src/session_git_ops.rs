//! The values of git on a project-home session's target worktree (`#project-home` 7/7), and the
//! activity gate over them.
//!
//! Commit and a plain push change no files under the target's agent, so they always run. Every
//! operation that rewrites the target's files or history — rebase, stash, reset, checkout, clean,
//! and a force-with-lease push — runs only while the target session is **inactive**, and is
//! refused naming it otherwise. A rebase that conflicts is aborted, leaving the worktree as it was,
//! and reports the conflicting paths.
//!
//! PRD: docs/ft/daemon/project-concept.md § Git tools.

use std::fmt;

/// `git reset` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// One git operation on a target worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitOp {
    /// Commit `paths` (every change when empty) with `message`.
    Commit {
        message: String,
        paths: Vec<String>,
    },
    /// Push the session's branch to its remote; `force_with_lease` rewrites the remote branch.
    Push {
        force_with_lease: bool,
    },
    Rebase {
        onto: String,
    },
    Stash,
    Reset {
        mode: ResetMode,
        to: String,
    },
    Checkout {
        to: String,
    },
    Clean,
}

/// The `GIT_*` environment every git command of an operation runs with — the identity the target
/// session's own commits and pushes are made under (its project's account, or the host's `gh`).
/// Empty when the target's identity does not resolve: the checkout's inherited identity applies.
///
/// A push goes to [`Self::remote_name`] — the project's remote — and authenticates with
/// [`Self::account_token`], which a daemon-run git has no other way to obtain: it is handed to git
/// through a per-command credential helper with the token in its environment, never on a command
/// line or in a log (`#orchestrators` 10/11).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PushIdentity {
    pub env: Vec<(String, String)>,
    /// The project's remote (`ProjectData.remote_name`); `origin` when `None`.
    pub remote_name: Option<String>,
    /// The project account's GitHub token, for a push over HTTPS. `None` when the project resolves
    /// no account: the checkout's own credentials apply.
    pub account_token: Option<String>,
}

impl fmt::Debug for PushIdentity {
    /// Never shows the token: an identity is logged with the operation it failed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PushIdentity")
            .field("env", &self.env)
            .field("remote_name", &self.remote_name)
            .field(
                "account_token",
                &self.account_token.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

/// What a git operation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitOpOutcome {
    Done {
        summary: String,
    },
    /// The rebase was aborted; the worktree is as it was before it.
    RebaseConflict {
        paths: Vec<String>,
    },
}

/// Why a git operation did not run or failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitOpError {
    /// The operation rewrites the target and its session is active.
    TargetActive {
        session_id: String,
    },
    /// The target has no checkout of its own to run git in.
    NoWorktree(crate::session_target::SessionTargetError),
    Git(String),
}

impl fmt::Display for GitOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetActive { session_id } => {
                write!(
                    f,
                    "session {session_id} is active; stop it before rewriting its worktree"
                )
            }
            Self::NoWorktree(refused) => write!(f, "{refused}"),
            Self::Git(msg) => write!(f, "git failed: {msg}"),
        }
    }
}

impl std::error::Error for GitOpError {}

/// Whether `op` may run only while the target session is inactive.
///
/// Commit and a plain push only add history or publish it, so they run beside an active agent. The
/// rest rewrite the target's files or history under it, and a force-with-lease push rewrites the
/// remote branch the agent builds on.
pub fn requires_inactive_target(op: &GitOp) -> bool {
    match op {
        GitOp::Commit { .. } => false,
        GitOp::Push { force_with_lease } => *force_with_lease,
        GitOp::Rebase { .. }
        | GitOp::Stash
        | GitOp::Reset { .. }
        | GitOp::Checkout { .. }
        | GitOp::Clean => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_history_or_file_rewriting_ops_require_an_inactive_target() {
        // Given every operation
        let ops = [
            (
                GitOp::Commit {
                    message: "m".into(),
                    paths: vec![],
                },
                false,
            ),
            (
                GitOp::Push {
                    force_with_lease: false,
                },
                false,
            ),
            (
                GitOp::Push {
                    force_with_lease: true,
                },
                true,
            ),
            (
                GitOp::Rebase {
                    onto: "origin/main".into(),
                },
                true,
            ),
            (GitOp::Stash, true),
            (
                GitOp::Reset {
                    mode: ResetMode::Hard,
                    to: "HEAD~1".into(),
                },
                true,
            ),
            (GitOp::Checkout { to: "main".into() }, true),
            (GitOp::Clean, true),
        ];

        // Then
        for (op, expected) in ops {
            assert_eq!(requires_inactive_target(&op), expected, "{op:?}");
        }
    }

    #[test]
    fn a_push_identity_never_shows_its_token() {
        // Given an identity carrying the account's token
        let identity = PushIdentity {
            account_token: Some("gho_secret".to_string()),
            ..PushIdentity::default()
        };

        // Then its debug form does not show it
        assert!(!format!("{identity:?}").contains("gho_secret"));
    }
}
