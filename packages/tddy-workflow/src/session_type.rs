//! The one session type no tool file declares: a session with no agent of its own.
//!
//! Every other session type is declared by a tool file's `extensions.session.session_type`
//! (`tddy-coding-agent-specs`), so nothing in Rust or TypeScript lists them. A session with zero
//! agents — a worktree and a session room, whose agents (if any) join it from its roster — has no
//! tool file to declare it, so its wire value is this constant, and every check of it goes through
//! [`is_no_agent_session_type`]. It lives here, the lowest crate every reader of a session type
//! already depends on.

/// The wire value of a session with no agent of its own. A tool file may not declare it.
pub const NO_AGENT_SESSION_TYPE: &str = "workspace";

/// Whether `session_type` (trimmed) names a session with no agent of its own.
#[must_use]
pub fn is_no_agent_session_type(session_type: &str) -> bool {
    session_type.trim() == NO_AGENT_SESSION_TYPE
}

/// The shared context globs a session with no agent of its own syncs (`workspace`, and any
/// session type no spec stands for): narrower than any agent's row, never the union of them.
pub const SHARED_CONTEXT_GLOBS: &[&str] = &["AGENTS.md", ".agents/**"];

/// The context globs a session syncs, from the globs its agent's spec declares
/// (`coding_agent.context_globs`), resolved by the caller that owns the registry.
///
/// No caller supplies globs of its own choosing: they come from the daemon's spec registry,
/// keyed by the session's persisted type, so a request can pick a spec's row but cannot name
/// a path set. `spec_globs` is `None` for a session with no agent (`workspace`, an unknown
/// type), which syncs only the shared base.
#[must_use]
pub fn context_globs(spec_globs: Option<&[String]>) -> Vec<String> {
    spec_globs.map(|globs| globs.to_vec()).unwrap_or_else(|| {
        SHARED_CONTEXT_GLOBS
            .iter()
            .map(ToString::to_string)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A caller's spec globs are the row a session syncs, as given.
    #[test]
    fn spec_globs_are_served_as_given() {
        // Given one agent's spec row (as its YAML declares it)
        let row: Vec<String> = ["AGENTS.md", "opencode.json", ".opencode/**"]
            .iter()
            .map(ToString::to_string)
            .collect();

        // When
        let globs = context_globs(Some(&row));

        // Then
        assert_eq!(globs, row);
    }

    /// A session with no agent falls to the shared base — narrower than any agent's list,
    /// never the union of them.
    #[test]
    fn a_session_with_no_agent_falls_to_the_shared_base() {
        // When
        let globs = context_globs(None);

        // Then
        assert!(!globs.contains(&".cursor/**".to_string()), "got {globs:?}");
        assert!(!globs.contains(&".claude/**".to_string()), "got {globs:?}");
        assert!(globs.contains(&"AGENTS.md".to_string()), "got {globs:?}");
    }

    #[test]
    fn the_no_agent_word_is_recognised_trimmed_and_nothing_else_is() {
        // When
        let recognised = [
            is_no_agent_session_type("workspace"),
            is_no_agent_session_type(" workspace "),
            is_no_agent_session_type("tool"),
            is_no_agent_session_type(""),
            is_no_agent_session_type("claude-cli"),
        ];

        // Then
        assert_eq!(recognised, [true, true, false, false, false]);
    }
}
