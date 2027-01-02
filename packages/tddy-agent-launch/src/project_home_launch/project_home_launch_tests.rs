//! Unit tests: a main launched from the `claude` spec is handed its tool set through the spec's
//! slots, and gets what the hand-built launch gave it.

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::path::Path;
use std::sync::Arc;
use tddy_actions_testing::a_tool_host;

use pretty_assertions::assert_eq;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};

use super::*;
use crate::cli_agent_steps::host_launch_slots::render_host_launch_slots;
use crate::cli_agent_steps::host_launch_slots::HostLaunchSlots;
use crate::harness_from_spec::{harness_template_params, HarnessLaunch};
use crate::spec_launch::{launch_host_pty, HostCodingAgents, HostPtySession};

const A_MAIN: &str = "01a16dc6-ab4c-7dc3-844e-baca4514f86e";
/// What the stub `claude` prints once it has recorded its argv.
const LAUNCHED: &str = "STUB LAUNCHED";
/// The tools the main is given as pre-approved.
const A_MAINS_TOOLS: [&str; 2] = [
    "mcp__tddy-tools__ListProjectSessions",
    "mcp__tddy-tools__Read",
];

fn an_executable(path: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A stub `claude` that writes its argv (one entry per line, `$0` first) to `argv_file`, and a
/// stub `tddy-tools`, in `dir`.
fn the_stub_binaries(dir: &Path, argv_file: &Path) {
    an_executable(
        &dir.join("claude"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$0\" \"$@\" > '{}'\necho '{LAUNCHED}'\ncat\n",
            argv_file.display()
        ),
    );
    an_executable(&dir.join("tddy-tools"), "#!/bin/sh\nexit 0\n");
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn a_main_launched_from_the_claude_spec_gets_its_tool_flags_and_mcp_file_from_the_slots() {
    // Given — a main's wiring, and a host whose coding agents resolve to stubs
    let stubs = tempfile::tempdir().unwrap();
    let stub_dir = std::fs::canonicalize(stubs.path()).unwrap();
    let records = tempfile::tempdir().unwrap();
    let argv_file = records.path().join("argv");
    the_stub_binaries(&stub_dir, &argv_file);
    let tddy_tools = stub_dir.join("tddy-tools");
    let empty_tools_dir = tempfile::tempdir().unwrap();
    let agents = HostCodingAgents::new(
        tddy_coding_agent_specs::load_agent_registry(
            &tddy_fs_testing::DiskFs,
            empty_tools_dir.path(),
        )
        .unwrap(),
        Arc::new(
            a_tool_host(std::sync::Arc::new(tddy_fs_testing::DiskFs))
                .with_path([stub_dir.clone()])
                .build(),
        ),
    );
    let config = DaemonConfig::default();
    let data_dir = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();
    let worktree = tempfile::tempdir().unwrap();
    let wiring = project_home_wiring_on(
        &tddy_fs_testing::DiskFs,
        ProjectHomeLaunch {
            role: "project-home",
            config: &config,
            agent_tool_socket: &data_dir.path().join("agent.sock"),
            session_dir: session_dir.path(),
            session_id: A_MAIN,
            agent_session_token: "minted-for-the-agent",
            tddy_tools_path: &tddy_tools,
            allowed_tools: strings(&A_MAINS_TOOLS),
        },
    )
    .expect("a main's wiring is built");
    let (extra_args, toolset) = spec_role_launch(wiring.main.as_ref());
    let manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );

    // When the main is launched through the generic host launch, from the `claude` spec
    let agent = agents
        .resolve("claude", None)
        .expect("the claude agent resolves");
    let params = harness_template_params(&HarnessLaunch {
        model: "opus",
        session_id: Some(A_MAIN),
        ..HarnessLaunch::default()
    });
    let mut slots = render_host_launch_slots(
        &tddy_fs_testing::DiskFs,
        &agent,
        worktree.path(),
        session_dir.path(),
        HostLaunchSlots {
            toolset,
            ..HostLaunchSlots::default()
        },
    )
    .expect("the main's slots render");
    slots.argv_extra.extend(extra_args);
    let handle = launch_host_pty(
        &tddy_fs_testing::DiskFs,
        &agent,
        &params,
        &slots,
        worktree.path(),
        HostPtySession {
            manager: &manager,
            session_id: A_MAIN,
            session_type: "claude-cli",
            model: "opus",
            env: wiring.env,
            os_user: None,
        },
        None,
    )
    .await
    .expect("the main is launched");
    a_capture_showing(&handle.capture, LAUNCHED, PTY_STUB_OUTPUT).await;

    // Then — the allow, deny and strict MCP flags are the slots', in slot order, before the role's
    // own prompt flag
    let mcp_config = session_dir.path().join("claude-mcp-config.json");
    let prompt_file = session_dir.path().join(PROJECT_HOME_PROMPT_BASENAME);
    let mut expected = strings(&[
        stub_dir.join("claude").to_str().unwrap(),
        "--model",
        "opus",
        "--session-id",
        A_MAIN,
        "--permission-mode",
        "auto",
    ]);
    for tool in A_MAINS_TOOLS {
        expected.extend(["--allowedTools".to_string(), tool.to_string()]);
    }
    for tool in tddy_session_split::split_session::NATIVE_FILESYSTEM_TOOLS {
        expected.extend(["--disallowedTools".to_string(), (*tool).to_string()]);
    }
    expected.extend(strings(&[
        "--mcp-config",
        mcp_config.to_str().unwrap(),
        "--strict-mcp-config",
        "--append-system-prompt-file",
        prompt_file.to_str().unwrap(),
    ]));
    let argv: Vec<String> = std::fs::read_to_string(&argv_file)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(argv, expected);

    // And the MCP file the slot wrote is the one a split launch with no transport writes, byte for byte
    let from_the_slot = std::fs::read(&mcp_config).expect("the slot wrote the MCP config");
    let split_agent = tddy_session_split::agent_argv::split_agent_spec(
        &tddy_coding_agent_specs::CodingAgentRegistry::builtin()
            .expect("the built-in coding agents load"),
    )
    .expect("the built-in registry holds the split agent");
    tddy_session_split::agent_argv::split_claude_extra_args(
        &tddy_fs_testing::DiskFs,
        &split_agent,
        session_dir.path(),
        &tddy_tools.to_string_lossy(),
        &[],
        &[],
    )
    .expect("the split launch writes its MCP config");
    assert_eq!(
        String::from_utf8(from_the_slot).unwrap(),
        std::fs::read_to_string(&mcp_config).unwrap()
    );
}

#[test]
fn main_agent_flags_spec_launch_for_routes_antigravity_via_system_prompt_file_and_keeps_claude_unchanged(
) {
    // Given
    let flags = MainAgentFlags {
        prompt_file: std::path::PathBuf::from("/tmp/sess/project-home-prompt.md"),
        session_dir: std::path::PathBuf::from("/tmp/sess"),
        tddy_tools_path: std::path::PathBuf::from("/usr/bin/tddy-tools"),
        allowed_tools: strings(&A_MAINS_TOOLS),
    };
    let claude_spec =
        tddy_coding_agent_specs::embedded_spec("claude").expect("claude spec is built in");
    let agy_spec = tddy_coding_agent_specs::embedded_spec("antigravity")
        .expect("antigravity spec is built in");

    // When
    let (claude_prompt_args, claude_prompt_file, claude_toolset) =
        flags.spec_launch_for(&claude_spec);
    let (agy_prompt_args, agy_prompt_file, agy_toolset) = flags.spec_launch_for(&agy_spec);

    // Then Claude's launch stays identical to `spec_launch`
    assert_eq!(
        claude_prompt_args,
        vec![
            "--append-system-prompt-file".to_string(),
            "/tmp/sess/project-home-prompt.md".to_string(),
        ]
    );
    assert_eq!(claude_prompt_file, None);
    assert_eq!(claude_toolset.allowed_tools, strings(&A_MAINS_TOOLS));
    assert_eq!(claude_toolset.denied_tools, MainAgentFlags::denied_tools());

    // And Antigravity routes the role prompt via `system_prompt_file` and uses agy tool patterns
    assert!(
        agy_prompt_args.is_empty(),
        "antigravity must not receive CLI prompt flags: {agy_prompt_args:?}"
    );
    assert_eq!(
        agy_prompt_file,
        Some(std::path::PathBuf::from("/tmp/sess/project-home-prompt.md"))
    );
    assert_eq!(
        agy_toolset.allowed_tools,
        vec!["mcp(tddy-tools/*)".to_string()]
    );
    assert_eq!(
        agy_toolset.denied_tools,
        vec![
            "write_file(*)".to_string(),
            "command(*)".to_string(),
            "execute_url(*)".to_string(),
        ]
    );
    assert!(agy_toolset.mcp.is_some());
}
