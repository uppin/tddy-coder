//! How far an authored session-action manifest is pre-validated before spending a host round-trip.
//!
//! The manifest rules are this crate's; what an agent is asked for, and how the YAML is taken out of
//! its answer, belong to the crate that speaks MCP (`tddy_tools`).

use super::{parse_action_manifest_yaml, validate_authored_manifest, ActionManifest};

/// Upper bound on the authored manifest text — a manifest is a small YAML file; anything larger
/// is a runaway generation, not an action.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;

/// In-jail pre-validation: parse, bound, and sanity-check an authored manifest before spending a
/// host round-trip. The host's `EstablishAction` handler repeats all of this authoritatively.
pub fn prevalidate_manifest_yaml(yaml: &str) -> Result<ActionManifest, String> {
    if yaml.trim().is_empty() {
        return Err("the reply contained no YAML".to_string());
    }
    if yaml.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "manifest is {} bytes; the limit is {MAX_MANIFEST_BYTES}",
            yaml.len()
        ));
    }
    let manifest = parse_action_manifest_yaml(yaml).map_err(|e| e.to_string())?;
    validate_authored_manifest(&manifest).map_err(|e| e.to_string())?;
    Ok(manifest)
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

    // ─── prevalidate_manifest_yaml ──────────────────────────────────────────────

    /// The canonical valid manifest passes pre-validation.
    #[test]
    fn a_valid_manifest_prevalidates() {
        let manifest = prevalidate_manifest_yaml(VALID_MANIFEST)
            .expect("the canonical manifest must validate");
        assert_eq!(manifest.id, "run-core-tests");
        assert_eq!(manifest.command[0], "cargo");
    }

    /// Unknown YAML keys are rejected (deny_unknown_fields), matching the host parser.
    #[test]
    fn a_manifest_with_unknown_keys_is_rejected() {
        let yaml = format!("{VALID_MANIFEST}bogus_key: 1\n");
        prevalidate_manifest_yaml(&yaml).expect_err("unknown keys must be rejected");
    }

    /// An empty command vector is rejected before any host round-trip.
    #[test]
    fn an_empty_command_is_rejected() {
        let yaml = "\
version: 1
id: nothing
summary: does nothing
architecture: native
command: []
";
        let err = prevalidate_manifest_yaml(yaml).expect_err("empty argv must be rejected");
        assert!(err.contains("command"), "got: {err}");
    }

    /// A path-traversal id (`../x`, `a/b`) is rejected — the id becomes a filename under the
    /// session actions dir on the host.
    #[test]
    fn a_path_traversal_id_is_rejected() {
        for bad_id in ["../escape", "a/b", "a.b"] {
            let yaml = format!(
                "version: 1\nid: {bad_id}\nsummary: s\narchitecture: native\ncommand: [echo]\n"
            );
            let err = prevalidate_manifest_yaml(&yaml)
                .expect_err(&format!("id {bad_id:?} must be rejected"));
            assert!(err.contains("id"), "got: {err}");
        }
    }

    /// A non-compiling `input_schema` is caught in the retry loop, not shipped to the host.
    #[test]
    fn a_broken_input_schema_is_rejected() {
        let yaml = "\
version: 1
id: with-schema
summary: s
architecture: native
command: [echo]
input_schema:
  type: 42
";
        let err = prevalidate_manifest_yaml(yaml).expect_err("a broken schema must be rejected");
        assert!(err.contains("input_schema"), "got: {err}");
    }

    /// An oversized manifest is a runaway generation, rejected by the byte cap.
    #[test]
    fn an_oversized_manifest_is_rejected() {
        let yaml = format!("{VALID_MANIFEST}# {}\n", "x".repeat(MAX_MANIFEST_BYTES));
        let err = prevalidate_manifest_yaml(&yaml).expect_err("oversized YAML must be rejected");
        assert!(err.contains("bytes"), "got: {err}");
    }
}
