//! The tool lists a Claude launch is given: what its `tool_allow` and `tool_deny` slots take.
//!
//! The slots (`tddy-coding-agent-specs`' slots) say *where* a list goes on the command line; these
//! say *what* is in it. They are Claude's and `tddy`'s vocabulary, so they live with the spec files
//! rather than in the jail crates, which name no agent (`#agent-tools 10/12`).

/// Exec tool names served by the daemon `ExecuteTool` RPC for workspace/sandbox sessions.
///
/// Must stay in sync with `tddy_tool_engine::tool_catalog`.
pub fn workspace_exec_tool_names() -> &'static [&'static str] {
    &[
        "Read",
        "Write",
        "StrReplace",
        "Delete",
        "Grep",
        "Glob",
        "Shell",
        "Await",
        "ReadLints",
        "SemanticSearch",
    ]
}
