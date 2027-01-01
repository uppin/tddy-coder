//! The git environment a session's own commits are made under.
//!
//! A session's checkout is a worktree of somebody's repository, and `git` in it would otherwise
//! author commits as whatever `user.name` that checkout inherited — the machine's global config,
//! or nothing at all. Neither is the answer this daemon wants: the commits belong to the GitHub
//! account the **project** assigns (`#keyring` 5/9), and that account is the same one whose token
//! authenticates the push.
//!
//! So the environment is built from an [`ActingIdentity`] and from nothing else. There is no
//! variant of this function that reads the process environment, and none that takes a name and
//! email separately — the single argument is what keeps the identity and the token that pushes it
//! from drifting apart, because there is only one value they can both come from.
//!
//! Git's ssh is routed through the session's wrapper (`GIT_SSH_COMMAND`,
//! [`crate::session_ssh_key::AGENT_GIT_SSH_COMMAND`]), so the agent's own `git fetch`/`git push`
//! over SSH asks the session's host to unlock the key (`#key-unlock` 4/7) rather than failing.
//!
//! # Not the snapshot identity
//!
//! `session_room::publish_wip_ref` signs its work-in-progress commits as `tddy-daemon` and goes on
//! doing so. Those objects are a *measurement* of the agent's working tree, not the agent's work,
//! and attributing them to a person's GitHub account would put commits in a person's name that
//! the person never made. The two identities are separate on purpose; this module owns one of them.

use tddy_accounts_records::{ActingIdentity, GitIdentity};

/// The four `git` environment variables a session's commits are made under.
///
/// Author and committer are the same account: a session's commit has one maker. Returned as pairs
/// rather than applied to a `Command` here, because the caller that spawns the agent is the only
/// thing that knows which process they belong on — and because a list of pairs is something a test
/// can read without running `git`.
#[must_use]
pub fn session_git_environment(acting: &ActingIdentity) -> Vec<(String, String)> {
    session_git_environment_of(&acting.git)
}

/// [`session_git_environment`] for a bare [`GitIdentity`] — the one a Local gh project derives from
/// the host's `gh` login, which has no vault account to build an [`ActingIdentity`] from.
///
/// Git's ssh is routed through the session's wrapper ([`crate::session_ssh_key::
/// agent_git_ssh_environment`]), so the agent's own `git fetch`/`git push` over SSH asks the
/// session's host to unlock the key instead of failing.
#[must_use]
pub fn session_git_environment_of(git: &GitIdentity) -> Vec<(String, String)> {
    let GitIdentity { name, email } = git;
    [
        ("GIT_AUTHOR_NAME", name),
        ("GIT_AUTHOR_EMAIL", email),
        ("GIT_COMMITTER_NAME", name),
        ("GIT_COMMITTER_EMAIL", email),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value.clone()))
    .chain(crate::session_ssh_key::agent_git_ssh_environment())
    .collect()
}
