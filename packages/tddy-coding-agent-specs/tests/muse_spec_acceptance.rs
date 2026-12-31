//! Acceptance: `specs/muse.yaml` launches Muse with argv the installed `muse` accepts —
//! no `--hooks` flag exists (1.5.5 refuses it, and `--continue` alike), so a start is
//! `[--model M] [PROMPT]` and a resume is `resume --last`. The repo-bound permission policy
//! (#1360/#1361) reaches the launch merged into the one `-c hooks=…` entry instead: the
//! `muse-config-arg` adapter folds `.agents/permissions/muse-hooks.json` in beside the
//! daemon's own hooks when the worktree carries it.

use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_agent_backend_hooks::claude_hooks::HookCommandParams;
use tddy_coding_agent_specs::slots::{render, SlotInputs};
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
fn muse_yaml_renders_no_hooks_flag_on_start_and_resume() {
    // Given
    let (_home, registry) = the_builtin_registry();
    let spec = registry.get("muse").expect("muse is built in");
    let binary = Path::new("/usr/local/bin/muse");

    // When
    let start = tddy_coding_agent_specs::render_run_argv(
        spec,
        binary,
        &[("model", "muse-wonder-1.0"), ("prompt", "fix bug")],
        &[],
    )
    .expect("start renders");
    let resume = tddy_coding_agent_specs::render_run_argv(spec, binary, &[], &["resume"])
        .expect("resume renders");

    // Then a start is model + prompt, and a resume is the `resume --last` subcommand —
    // neither carries a flag the installed `muse` would refuse.
    assert_eq!(
        start,
        vec![
            "/usr/local/bin/muse",
            "--model",
            "muse-wonder-1.0",
            "fix bug",
        ]
    );
    assert_eq!(resume, vec!["/usr/local/bin/muse", "resume", "--last"]);
}

fn a_session() -> HookCommandParams<'static> {
    HookCommandParams {
        tddy_tools_path: "/usr/local/bin/tddy-tools",
        daemon_url: "http://127.0.0.1:8899",
        session_id: "sess-abc123",
        os_user: "alice",
        hook_token: "tok-xyz",
        daemon_socket: Some("/tmp/tddy-agent-tools.sock"),
        answer_wait_secs: 120,
        remote_log: None,
        route_env: &[],
        orchestrator_guard: false,
    }
}

fn the_muse_hooks_value(workdir: &Path) -> serde_json::Value {
    let (_home, registry) = the_builtin_registry();
    let spec = registry.get("muse").expect("muse is built in");
    let inputs = SlotInputs {
        workdir: workdir.to_path_buf(),
        scratch_dir: workdir.to_path_buf(),
        mcp_server: None,
        allowed_tools: Vec::new(),
        denied_tools: Vec::new(),
        permission_prompt_tool: None,
        preamble: None,
        append_system_prompt_file: None,
        hooks: Some(a_session()),
        home: None,
        session_id: None,
    };
    let rendered = render(&tddy_fs_testing::DiskFs, spec, &inputs).expect("the slots render");
    assert_eq!(
        rendered.argv_extra.len(),
        2,
        "one -c hooks entry: {rendered:?}"
    );
    assert_eq!(rendered.argv_extra[0], "-c");
    let value = rendered.argv_extra[1]
        .strip_prefix("hooks=")
        .expect("a hooks= entry");
    serde_json::from_str(value).expect("the hooks= value is JSON")
}

#[test]
fn the_muse_hooks_value_merges_the_worktrees_repo_policy() {
    // Given a worktree carrying the repo-bound permission policy
    let workdir = tempfile::tempdir().unwrap();
    let manifest = workdir.path().join(".agents/permissions");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("muse-hooks.json"),
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":".agents/permissions/repo-policy.sh"}]}]}}"#,
    )
    .unwrap();

    // When
    let hooks = the_muse_hooks_value(workdir.path());

    // Then the repo's Bash entry rides beside the daemon's own PreToolUse entry, in the
    // one `-c hooks=` value — the daemon's eight events are all still there.
    assert_eq!(hooks.as_object().map(|hooks| hooks.len()), Some(8));
    let pre_tool_use = hooks["PreToolUse"].as_array().expect("a PreToolUse array");
    assert_eq!(pre_tool_use.len(), 2);
    assert_eq!(pre_tool_use[0]["matcher"], "request_user_input");
    assert_eq!(pre_tool_use[1]["matcher"], "Bash");
    assert_eq!(
        pre_tool_use[1]["hooks"][0]["command"],
        ".agents/permissions/repo-policy.sh"
    );
}

#[test]
fn the_muse_hooks_value_stands_alone_without_a_repo_policy() {
    // Given a worktree with no `.agents/permissions/muse-hooks.json`
    let workdir = tempfile::tempdir().unwrap();

    // When
    let hooks = the_muse_hooks_value(workdir.path());

    // Then only the daemon's hooks are installed
    assert_eq!(hooks.as_object().map(|hooks| hooks.len()), Some(8));
    assert_eq!(hooks["PreToolUse"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_malformed_repo_policy_refuses_the_muse_hooks_render() {
    // Given a worktree whose repo policy manifest is not the documented shape
    let workdir = tempfile::tempdir().unwrap();
    let manifest = workdir.path().join(".agents/permissions");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(manifest.join("muse-hooks.json"), "not json").unwrap();

    // When / Then the launch is refused rather than silently dropping the policy
    let (_home, registry) = the_builtin_registry();
    let spec = registry.get("muse").expect("muse is built in");
    let inputs = SlotInputs {
        workdir: workdir.path().to_path_buf(),
        scratch_dir: workdir.path().to_path_buf(),
        mcp_server: None,
        allowed_tools: Vec::new(),
        denied_tools: Vec::new(),
        permission_prompt_tool: None,
        preamble: None,
        append_system_prompt_file: None,
        hooks: Some(a_session()),
        home: None,
        session_id: None,
    };
    let refused = render(&tddy_fs_testing::DiskFs, spec, &inputs);
    assert!(
        refused.is_err(),
        "a malformed policy must refuse: {refused:?}"
    );
}
