//! Which of the candidate agent sockets an operation uses: what each one answers, and the order
//! of preference between those answers.

use std::path::PathBuf;

use super::ask_for_identities;

/// What answering — or not answering — at a candidate socket establishes about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AgentCandidateState {
    /// The agent answered and holds at least one identity.
    HoldingKeys,
    /// The agent answered and holds nothing.
    Empty,
    /// Nobody answered there: a stale socket file, or an agent that would not speak.
    Unreachable,
}

/// Ask the agent at `path` what it holds, as [`AgentCandidateState`].
pub(super) fn probe_agent_candidate(path: &PathBuf) -> AgentCandidateState {
    match std::os::unix::net::UnixStream::connect(path) {
        Ok(stream) => match ask_for_identities(stream) {
            Ok(keys) if !keys.is_empty() => AgentCandidateState::HoldingKeys,
            Ok(_) => AgentCandidateState::Empty,
            Err(_) => AgentCandidateState::Unreachable,
        },
        Err(_) => AgentCandidateState::Unreachable,
    }
}

/// The candidate an operation should use: the first holding keys, else the first that answers
/// at all, else — nothing established about any of them — the first candidate, handed back so
/// connecting to it can report its own error rather than a fabricated "no agent".
pub(super) fn preferred_agent_socket(
    candidates: &[PathBuf],
    probe: impl Fn(&PathBuf) -> AgentCandidateState,
) -> Option<PathBuf> {
    let mut first_empty = None;
    for candidate in candidates {
        match probe(candidate) {
            AgentCandidateState::HoldingKeys => return Some(candidate.clone()),
            AgentCandidateState::Empty => {
                first_empty.get_or_insert_with(|| candidate.clone());
            }
            AgentCandidateState::Unreachable => {}
        }
    }
    first_empty.or_else(|| candidates.first().cloned())
}
