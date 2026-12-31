//! The values of a checkout on a target: what a cut is asked for, and what it left or why not.

use std::fmt;
use std::time::Duration;

use tddy_remote_shell_contract::RemoteShellError;

/// The wall-clock bound on a clone or a fetch on the target. How long one takes depends on the
/// repository's size and the target's network, so it is the operator's call rather than the
/// shell's one-minute default: a few hours lets a big repository arrive over a slow link, and still
/// ends a transfer that has stalled for good.
pub const REMOTE_GIT_TRANSFER_DEADLINE: Duration = Duration::from_secs(4 * 60 * 60);

/// The remote-tracking refs a new branch that names no base is cut from, in order: what a cut on
/// the daemon's host resolves (`remote::resolve_default_integration_base_ref`), read from the
/// target's clone. Its remote is `origin`, because the cut clones it.
pub const DEFAULT_BASE_REFS: [&str; 3] = ["origin/master", "origin/main", "origin/HEAD"];

/// The branch a remote worktree is cut on, as the start asked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteBranch {
    /// Create `name` from `base_ref` (a remote-tracking ref such as `origin/main`) and check it out.
    /// `None` branches from the clone's own default integration base, resolved on the target
    /// after its fetch ([`DEFAULT_BASE_REFS`]).
    NewFrom {
        name: String,
        base_ref: Option<String>,
    },
    /// Check out the branch `name` the clone already has, fetching it first.
    Existing { name: String },
}

/// What a remote cut needs to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteWorktreeRequest {
    /// The project's git URL: what is cloned when the target has no clone yet, and what names the
    /// clone's directory (`qape-hq` for `git@github.com:wix-private/qape-hq.git`).
    pub git_url: String,
    /// The session whose worktree is cut; names the worktree directory.
    pub session_id: String,
    pub branch: RemoteBranch,
}

/// A checkout on the target, as the cut left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCheckout {
    /// The project's clone on the target: `<home>/.tddy/repos/<repository>`.
    pub root: String,
    /// The session's worktree: `<root>/.worktrees/<session id>`.
    pub worktree: String,
    /// The branch checked out there.
    pub branch: String,
}

/// Why a checkout could not be made on the target. Every variant that comes from a command the
/// target ran carries what the target printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteCheckoutError {
    /// The target user's home could not be read. Carries the target's words.
    HomeUnresolved(String),
    /// `git clone <url>` failed on the target. Carries the URL and the target's stderr.
    Clone { url: String, stderr: String },
    /// `git fetch` failed on the target. Carries the stderr.
    Fetch(String),
    /// `git worktree add` failed on the target. Carries the stderr.
    Worktree(String),
    /// A new branch named no base, and the clone has none of [`DEFAULT_BASE_REFS`] to branch
    /// from. Carries the clone's root.
    NoDefaultBase { root: String },
    /// The shell itself failed: unreachable, timed out.
    Shell(RemoteShellError),
}

impl fmt::Display for RemoteCheckoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeUnresolved(words) => {
                write!(f, "the target did not say where its home is: {words}")
            }
            Self::Clone { url, stderr } => {
                write!(f, "cloning {url} on the target failed: {stderr}")
            }
            Self::Fetch(stderr) => write!(f, "fetching on the target failed: {stderr}"),
            Self::Worktree(stderr) => {
                write!(f, "adding the worktree on the target failed: {stderr}")
            }
            Self::NoDefaultBase { root } => write!(
                f,
                "the clone at {root} on the target has none of {} to branch a new branch from",
                DEFAULT_BASE_REFS.join(", ")
            ),
            Self::Shell(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for RemoteCheckoutError {}

impl From<RemoteShellError> for RemoteCheckoutError {
    fn from(error: RemoteShellError) -> Self {
        Self::Shell(error)
    }
}
