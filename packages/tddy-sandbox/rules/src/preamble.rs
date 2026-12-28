//! The managed-codebase preamble: the text that leads an agent's guidance files in a context
//! directory, and the pure composition around it.
//!
//! The directory an agent gets as its working directory when the codebase is managed looks like a
//! repository and is not one: it holds only what the session's backend reads for guidance, copied
//! out of the *target* repo under that backend's glob allow-list. The one thing standing between an
//! agent and that mismatch is the preamble, which is why it leads `CLAUDE.md`/`AGENTS.md` rather
//! than trailing them — the rule that the codebase is elsewhere has to be read before the project's
//! own thousands of words, not after.
//!
//! Writing it into the directory is the implementation's (`tddy-sandbox`'s context-dir sync).
//!
//! PRD: docs/ft/daemon/agent-context-sync.md

use std::path::PathBuf;

/// Prepended to CLAUDE.md and AGENTS.md in the context dir.
pub const MANAGED_CODEBASE_PREAMBLE: &str = r#"## Managed Codebase

The real codebase is MANAGED — it is NOT in this local directory.
This directory holds only a synced copy of that codebase's agent configuration.

You MUST use the `mcp__tddy-tools__*` tools (Read, Write, StrReplace, Delete, Grep, Glob, Shell,
Await, ReadLints, SemanticSearch) for ALL file and shell operations.
Do not use native tools to interact with the codebase.

This directory is owned by the sync: the guidance files and the agent-configuration trees
beside them are re-read from the managed codebase while the session runs, and anything you write
under those paths is replaced. Keep your work in the codebase itself, through the tools above.
"#;

// The files an agent reads for guidance are its spec's `instructions.files`, passed in by
// every caller (`guidance_files`): the preamble leads each of them, and each is written even
// when the target repo has none — a repo with no guidance file would otherwise leave the
// agent with nothing telling it where its codebase is. One list, read from the agent's YAML
// spec, so a new agent's guidance files need no second spelling anywhere.

/// Carried at the head of the preamble while the last re-sync is known to have failed.
///
/// Deliberately wordier than the bare word "stale": [`without_stale_marker`] strips it by exact
/// text, so a project whose own `CLAUDE.md` discusses stale caches must not have its content
/// mangled when the line is cleared.
const CONTEXT_STALE_MARKER: &str = "> **THIS CONTEXT IS STALE** — the last re-sync from the managed codebase failed, so the guidance below may no longer match it.";

/// One agent and the exec-catalog tools it handles instead of the main agent, for rendering a
/// per-agent breakdown in the managed-codebase preamble.
pub struct SubagentReplacement<'a> {
    pub name: &'a str,
    pub replaced: &'a [&'a str],
}

/// Managed-codebase preamble, optionally naming one or more subagents that each replace some of
/// the listed tools. With an empty `replacements` slice (or every entry's `replaced` empty), this
/// is exactly [`MANAGED_CODEBASE_PREAMBLE`]. Otherwise one enforcement paragraph is appended naming
/// each replacing agent next to its own replaced tools.
///
/// A replaced `Shell` gets its own paragraph instead of the generic subagent-delegation hint:
/// commands then run only through declarative **session actions** (`request_action` — authored
/// by the Shell-replacing agent — then `invoke_action`; see docs/ft/coder/no-bash-mode.md).
pub fn managed_codebase_preamble(
    replacements: &[SubagentReplacement<'_>],
    guidance_files: &[PathBuf],
) -> String {
    let mut preamble = MANAGED_CODEBASE_PREAMBLE.to_string();
    if !guidance_files.is_empty() {
        let names: Vec<String> = guidance_files
            .iter()
            .map(|path| format!("`{}`", path.display()))
            .collect();
        preamble.push_str(&format!(
            "\nThe guidance files owned by the sync are: {}.\n",
            names.join(", ")
        ));
    }

    let shell_author = replacements
        .iter()
        .find(|r| r.replaced.contains(&"Shell"))
        .map(|r| r.name);

    // Generic delegation clauses cover every replaced tool except Shell, whose replacement is
    // surfaced through the session-action tools rather than subagent_prompt.
    let clauses: Vec<String> = replacements
        .iter()
        .filter_map(|r| {
            let delegated: Vec<&str> = r
                .replaced
                .iter()
                .filter(|t| **t != "Shell")
                .copied()
                .collect();
            if delegated.is_empty() {
                return None;
            }
            Some(format!(
                "{} — handled by the `{}` subagent",
                delegated.join(", "),
                r.name
            ))
        })
        .collect();
    if !clauses.is_empty() {
        let agent_hint = if clauses.len() > 1 {
            " (pass `agent: \"<name>\"` to select which subagent)"
        } else {
            ""
        };
        preamble.push_str(&format!(
            "\n\
The following tools are NOT available as direct tools — they are handled by specialized \
subagents instead: {}.\n\
Use `mcp__tddy-tools__subagent_new_session`{} and `mcp__tddy-tools__subagent_prompt` to perform \
those operations.\n\
A `subagent_prompt` that is still running after its grace period returns `{{responseId, pending: \
true}}` instead of an answer — the turn is still going, and `mcp__tddy-tools__subagent_await` \
collects its outcome under that `responseId`.\n",
            clauses.join("; "),
            agent_hint
        ));
    }

    if let Some(author) = shell_author {
        preamble.push_str(&format!(
            "\n\
Shell is NOT available in this session. Commands run only through declarative session actions:\n\
1. `mcp__tddy-tools__request_action` — describe the command you need in natural language; the \
`{author}` agent writes a bounded action manifest for it.\n\
2. `mcp__tddy-tools__list_actions` — list the actions already established.\n\
3. `mcp__tddy-tools__invoke_action` — run an established action by id.\n\
Prefer reusing an established action over requesting a near-duplicate; request narrow, \
single-purpose actions (e.g. one per test suite) rather than broad wrappers.\n"
        ));
    }
    preamble
}

/// `body` with `preamble` in front of it, separated by a blank line so the preamble's last line and
/// the project's first heading do not run together into one markdown block.
///
/// Composing an already-composed file is a no-op. Re-sync rewrites `CLAUDE.md` from the repo's
/// bytes every time it changes, so a caller that fed this its own previous output would otherwise
/// double the notice on every tick.
pub fn prepend_preamble(preamble: &str, body: &str) -> String {
    let preamble = preamble.trim();
    if body.trim_start().starts_with(preamble) {
        return body.to_string();
    }
    format!("{preamble}\n\n{body}")
}

/// `content` carrying the staleness line, or `content` unchanged if it already carries it.
///
/// The line goes at the head, above the preamble it qualifies: a link that is down for ten ticks
/// must warn once, not bury the guidance under ten identical lines.
pub fn with_stale_marker(content: &str) -> String {
    if content.contains(CONTEXT_STALE_MARKER) {
        return content.to_string();
    }
    format!("{CONTEXT_STALE_MARKER}\n\n{content}")
}

/// `content` with the staleness line removed, byte-identical to what it was marked from.
///
/// A no-op on content that was never marked, so a syncer can call it on every success without
/// reading the file first.
pub fn without_stale_marker(content: &str) -> String {
    content.replace(&format!("{CONTEXT_STALE_MARKER}\n\n"), "")
}
