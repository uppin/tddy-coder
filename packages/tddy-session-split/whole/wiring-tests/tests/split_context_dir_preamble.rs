//! The split context dir's preamble tests, driven over the real context walk: the manifest and
//! reads go through `tddy-sandbox`'s `SandboxEffects` — the implementation of the context-tree
//! port — which a deep module's own tests may not depend on. Every assertion is the one the tests
//! carried in `tddy-session-split`'s own suite.

use std::sync::Arc;

use tddy_coding_agent_specs::CodingAgentSpec;
use tddy_fs_testing::DiskFs;
use tddy_service_interface::proto::session_agents_svc::SessionAgentEntry;
use tddy_session_files::context_sync::HostContextDirs;

use tddy_session_split::agent_argv;
use tddy_session_split::split_session::build_split_context_dir_on;

const CLAUDE_GLOBS: &[&str] = &[
    "CLAUDE.md",
    "AGENTS.md",
    ".claude/**",
    ".mcp.json",
    ".agents/**",
];

const A_GENEROUS_CONTEXT_CAP: u64 = 64 * 1024 * 1024;

/// The context directories as the host fills them: over the real disk and the real context walk.
fn disk_context_dirs() -> HostContextDirs {
    HostContextDirs {
        fs: tddy_fs_testing::disk_fs(),
        tree: std::sync::Arc::new(tddy_sandbox::SandboxEffects)
            .ports()
            .context_tree,
    }
}

/// A repository holding no agent guidance at all — the case that proves the notice is written
/// even when there is nothing to write it in front of.
fn a_repo_with_no_guidance() -> (
    tempfile::TempDir,
    tddy_session_files::context_sync::LocalWorktreeSource,
) {
    let repo = tempfile::tempdir().unwrap();
    let ports = std::sync::Arc::new(tddy_sandbox::SandboxEffects).ports();
    let tree = ports.context_tree;
    let source = tddy_session_files::context_sync::LocalWorktreeSource::new(
        tddy_workspace_bins::git_stub::git_program(),
        repo.path().to_path_buf(),
        CLAUDE_GLOBS.iter().map(ToString::to_string).collect(),
        vec![
            std::path::PathBuf::from("CLAUDE.md"),
            std::path::PathBuf::from("AGENTS.md"),
        ],
        A_GENEROUS_CONTEXT_CAP,
        Arc::new(DiskFs),
        tree,
    );
    (repo, source)
}

/// The split agent as a host with no operator overrides holds it.
fn the_builtin_split_agent() -> CodingAgentSpec {
    agent_argv::split_agent_spec(
        &tddy_coding_agent_specs::CodingAgentRegistry::builtin()
            .expect("the built-in coding agents load"),
    )
    .expect("the built-in registry holds the split agent")
}

/// One roster entry as the codebase daemon serves it over the wire.
fn an_agent_on_the_roster(name: &str, replaces: &[&str]) -> SessionAgentEntry {
    SessionAgentEntry {
        agent_id: format!("{name}@codebase-host"),
        name: name.to_string(),
        daemon_instance_id: "codebase-host".to_string(),
        label: format!("{name} (codebase-host)"),
        model: "qwen2.5-coder:7b".to_string(),
        replaces: replaces.iter().map(|t| (*t).to_string()).collect(),
        tools: vec!["Read".to_string(), "Glob".to_string(), "Grep".to_string()],
        codebase_session_id: String::new(),
        clone_state: 0,
        clone_error: String::new(),
        status: 0,
        last_activity: None,
        kind: 0,
        harness: String::new(),
        placement: 0,
        transport: String::new(),
        permission_policy: String::new(),
    }
}

#[test]
fn the_context_dir_tells_the_agent_its_codebase_is_elsewhere() {
    // Given
    let tmp = tempfile::tempdir().unwrap();
    let (_repo, source) = a_repo_with_no_guidance();

    // When
    let context = build_split_context_dir_on(
        &tddy_fs_testing::DiskFs,
        &disk_context_dirs(),
        &the_builtin_split_agent(),
        tmp.path(),
        &[],
        CLAUDE_GLOBS,
        &source,
    )
    .expect("context dir");

    // Then — an agent that opened its cwd expecting a repository learns why it is empty
    let claude_md = std::fs::read_to_string(context.join("CLAUDE.md")).expect("CLAUDE.md");
    assert!(
        claude_md.contains("mcp__tddy-tools__"),
        "the notice must name the tools that reach the real codebase; got:\n{claude_md}"
    );
}

#[test]
fn the_context_dir_names_the_agent_a_withdrawn_tool_went_to() {
    // Given
    let tmp = tempfile::tempdir().unwrap();

    // When
    let (_repo, source) = a_repo_with_no_guidance();
    let context = build_split_context_dir_on(
        &tddy_fs_testing::DiskFs,
        &disk_context_dirs(),
        &the_builtin_split_agent(),
        tmp.path(),
        &agent_argv::wire_roster_withdrawals(&[an_agent_on_the_roster("explorer", &["Grep"])]),
        CLAUDE_GLOBS,
        &source,
    )
    .expect("context dir");

    // Then — a main agent that finds `Grep` refused mid-turn is told where it went, rather
    // than being left to discover a tool it was offered is not callable
    let claude_md = std::fs::read_to_string(context.join("CLAUDE.md")).expect("CLAUDE.md");
    assert!(
        claude_md.contains("Grep \u{2014} handled by the `explorer` subagent"),
        "the notice must tie the withdrawn tool to the agent serving it; got:\n{claude_md}"
    );
}
