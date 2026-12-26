//! Acceptance: `specs/muse.yaml` launches Muse with the repo-bound permission policy —
//! `--hooks .agents/permissions/muse-hooks.json` on every start and resume (#1361) — so the
//! manifests from `.agents/permissions` register `repo-policy.sh` without a home-dir config.

use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_coding_agent_specs::CodingAgentRegistry;

fn the_builtin_registry() -> (tempfile::TempDir, CodingAgentRegistry) {
    let home = tempfile::tempdir().unwrap();
    let registry = CodingAgentRegistry::load(&tddy_fs_testing::DiskFs, &home.path().join("tools"))
        .expect("the built-ins load");
    (home, registry)
}

#[test]
fn muse_yaml_loads_with_its_session_type() {
    // Given
    let (_home, registry) = the_builtin_registry();

    // When
    let spec = registry.get("muse").expect("muse is built in");
    let session = registry
        .session_type("muse-cli")
        .expect("muse-cli is declared");

    // Then
    assert_eq!(session.tool_id, "muse");
    assert_eq!(spec.product(), "Muse Code");
}

#[test]
fn muse_yaml_renders_the_repo_hooks_flag_on_start_and_resume() {
    // Given
    let (_home, registry) = the_builtin_registry();
    let spec = registry.get("muse").expect("muse is built in");
    let binary = Path::new("/usr/local/bin/muse");

    // When
    let start = spec
        .render_run_argv(
            binary,
            &[("model", "muse-wonder-1.0"), ("prompt", "fix bug")],
            &[],
        )
        .expect("start renders");
    let resume = spec
        .render_run_argv(binary, &[], &["resume"])
        .expect("resume renders");

    // Then the hooks path is worktree-relative (the launch's working directory is its
    // worktree), and it comes before every other flag on both shapes.
    assert_eq!(
        start,
        vec![
            "/usr/local/bin/muse",
            "--hooks",
            ".agents/permissions/muse-hooks.json",
            "--model",
            "muse-wonder-1.0",
            "fix bug",
        ]
    );
    assert_eq!(
        resume,
        vec![
            "/usr/local/bin/muse",
            "--hooks",
            ".agents/permissions/muse-hooks.json",
            "--continue",
        ]
    );
}
