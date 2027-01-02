//! What to ask an agent for when it authors a session-action manifest, and how to get the YAML back
//! out of its answer. How far the manifest is pre-validated is the session-action engine's
//! (`SessionDirActions::prevalidate_manifest_yaml`), which owns the manifest rules.

/// Bounded correction loop with the author model: initial attempt + this many retries carrying
/// the previous validation error back as the next turn.
pub(crate) const MAX_AUTHOR_ATTEMPTS: usize = 3;

/// The authoring instructions sent to the action-author subagent. The author has READ/GLOB/GREP
/// over the (managed) codebase to look up real commands and paths before answering.
pub(crate) fn author_prompt(description: &str, suggested_id: Option<&str>) -> String {
    let id_hint = suggested_id
        .map(|id| format!("Use `{id}` as the manifest `id` if it fits.\n"))
        .unwrap_or_default();
    format!(
        "Write a session-action YAML manifest for the following request, and reply with ONLY \
         the YAML (inside <final_answer>...</final_answer> or a fenced code block).\n\
         \n\
         Request: {description}\n\
         {id_hint}\
         \n\
         Manifest schema (unknown keys are rejected):\n\
         - version: 1                      (required, literal)\n\
         - id: <kebab-case-name>           (required; letters, digits, `-`, `_` only)\n\
         - summary: <one line>             (required)\n\
         - architecture: native            (required, literal)\n\
         - command: [<program>, <arg>, …]  (required; a literal argv vector — the program and \
         each argument as its own list element. NO shell string, NO `sh -c`, NO placeholders or \
         templating.)\n\
         - input_schema: <JSON Schema object>   (optional; only if the caller must pass data)\n\
         - result_kind: test_summary            (optional; only for cargo-style test runs whose \
         output ends in a `test result:` totals line)\n\
         \n\
         Keep the command as narrow as the request allows (e.g. `[cargo, test, -p, some-pkg]` \
         rather than a broad wrapper). You may READ/GLOB/GREP the codebase first to find the \
         right program, package, or script name."
    )
}

/// Pull the manifest YAML out of the author's answer: a fenced code block when present
/// (`\u{60}\u{60}\u{60}yaml` or bare fences), otherwise the trimmed answer itself. The
/// `<final_answer>` envelope is already stripped by the subagent session loop.
pub(crate) fn extract_manifest_yaml(answer: &str) -> String {
    let trimmed = answer.trim();
    if let Some(fence_start) = trimmed.find("```") {
        let after_fence = &trimmed[fence_start + 3..];
        // Skip an info string like `yaml` up to the first newline.
        let body_start = after_fence.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &after_fence[body_start..];
        let body_end = body.find("```").unwrap_or(body.len());
        return body[..body_end].trim().to_string();
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_MANIFEST: &str = "\
version: 1
id: run-core-tests
summary: Run the tddy-core test suite
architecture: native
command: [cargo, test, -p, tddy-core]
";

    // ─── extract_manifest_yaml ──────────────────────────────────────────────────

    /// A bare YAML answer passes through trimmed.
    #[test]
    fn extract_returns_a_bare_yaml_answer_trimmed() {
        assert_eq!(
            extract_manifest_yaml(&format!("\n{VALID_MANIFEST}\n")),
            VALID_MANIFEST.trim()
        );
    }

    /// A fenced ```yaml block is unwrapped — models often fence even when told not to.
    #[test]
    fn extract_unwraps_a_fenced_yaml_block() {
        let answer = format!("Here is the manifest:\n```yaml\n{VALID_MANIFEST}```\n");
        assert_eq!(extract_manifest_yaml(&answer), VALID_MANIFEST.trim());
    }

    /// A bare fence (no info string) is unwrapped too.
    #[test]
    fn extract_unwraps_a_bare_fenced_block() {
        let answer = format!("```\n{VALID_MANIFEST}```");
        assert_eq!(extract_manifest_yaml(&answer), VALID_MANIFEST.trim());
    }

    /// The prompt names the agent's own suggestion when the call carried one, so the author is
    /// not left to invent an id the caller already chose.
    #[test]
    fn the_author_prompt_carries_a_suggested_id() {
        // When
        let prompt = author_prompt("run the tddy-core test suite", Some("run-core-tests"));

        // Then
        assert!(prompt.contains("run the tddy-core test suite"), "{prompt}");
        assert!(
            prompt.contains("Use `run-core-tests` as the manifest `id`"),
            "{prompt}"
        );
    }
}
