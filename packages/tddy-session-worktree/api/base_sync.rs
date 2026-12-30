//! The values of a branch's comparison with its base. The comparison itself is run by
//! `tddy-session-worktree`.

/// The two refs a comparison is made between, resolved to names and to commits.
///
/// Separated from the comparison so a caller polling every few seconds can key a cache on the whole
/// of it: a comparison between the same two commits can never produce a different answer, so such an
/// entry can never go stale — it only becomes unreachable when a ref moves. The ref *names* belong in
/// that key too, because the answer carries them: two branches sitting at the same commit are two rows
/// with the same counts and different identities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseSyncRefs {
    /// The ref the base resolved to, as a name — e.g. `origin/master` or `master`.
    pub base_ref: String,
    pub base_sha: String,
    /// The ref the head resolved to, as a name — e.g. `feature/x` or `origin/feature/x`.
    pub head_ref: String,
    pub head_sha: String,
}

/// How a branch stands against its base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchBaseSync {
    /// The base branch name that was probed, with any `<remote>/` prefix normalised off.
    pub base_branch: String,
    /// The ref the base actually resolved to. This — not what the caller asked for — is what a row
    /// naming the comparison must state: the counts are meaningless without the ref they came from.
    pub base_ref: String,
    /// The ref the head actually resolved to.
    pub head_ref: String,
    /// Commits on the base that the branch lacks.
    pub behind_count: u32,
    /// Commits on the branch that the base lacks.
    pub ahead_count: u32,
    pub has_conflicts: bool,
    /// The files that cannot be merged, sorted and deduplicated. Empty unless `has_conflicts`.
    pub conflicted_paths: Vec<String>,
}
