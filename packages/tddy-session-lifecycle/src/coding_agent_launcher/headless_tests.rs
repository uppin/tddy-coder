//! The headless command the daemon's launcher settles for a headless coding agent: its spec's
//! renderer, the route it runs on, the tool server it is handed, and the refusals that keep a launch
//! from running weaker than asked. Every launcher here has the coding agents installed against a host
//! of stub binaries, as a daemon has; what a turn renders from them is pinned by
//! `tests/headless_subagents_from_spec_acceptance.rs` and
//! `tests/headless_claude_subagent_from_spec_acceptance.rs`.

// Test-only: included via `mod` under `#[cfg(all(test, unix))]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::OnceLock;
use tddy_actions_testing::a_tool_host;

use super::*;
use crate::coding_agent_launcher::headless::sweep_headless_files_left_by_this_daemon;
use tddy_coding_agent_specs::load_agent_registry;
use tddy_coding_subagent::CodingAgentDef;
use tddy_coding_subagent_headless_files::headless_files::HEADLESS_DIR;
use tddy_core::provider_route::{RouteFile, RouteSecret};

/// The model every headless launch in these tests runs.
const MODEL: &str = "sonnet";
/// Where the launches' tool server resolves `tddy-tools` to.
const TDDY_TOOLS_PATH: &str = "/opt/tddy/bin/tddy-tools";
/// The credential the tool server mints for the agent. It must reach the MCP config, and nowhere else
/// these tests look.
const MINTED_TOKEN: &str = "minted-agent-token";
/// The environment variable the minted credential is handed to `tddy-tools` in.
const SESSION_TOKEN_ENV_NAME: &str = "TDDY_REMOTE_SESSION_TOKEN";
/// The session every launch serves.
const SESSION_ID: &str = "1780828020298-coding";
/// The conversation every launch serves.
const CONVERSATION: &str = "conv-1";

fn a_daemon_config() -> DaemonConfig {
    serde_yaml::from_str("users:\n  - github_user: u\n    os_user: u\n")
        .expect("daemon config should parse")
}

fn this_user() -> String {
    tddy_session_activity::user_sessions_path::username_for_uid(unsafe { libc::geteuid() })
        .expect("the test user has a passwd entry")
}

fn the_daemons_own_identity() -> DropContext {
    let (uid, gid) = unsafe { (libc::geteuid(), libc::getegid()) };
    DropContext {
        uid,
        gid,
        privileged: false,
        setpriv: None,
    }
}

/// A headless launch of `harness` on the model every test runs, for a conversation of its own.
fn a_headless_launch(harness: &str, worktree: &Path) -> CodingAgentLaunch {
    CodingAgentLaunch {
        session_dir: None,
        def: CodingAgentDef {
            name: "plain-agent".to_string(),
            label: None,
            harness: harness.to_string(),
            model: MODEL.to_string(),
            provider_account: None,
        },
        session_id: SESSION_ID.to_string(),
        session_os_user: this_user(),
        worktree: worktree.to_path_buf(),
        managed: false,
        session_token: "caller-session-token".to_string(),
        conversation_id: Some(CONVERSATION.to_string()),
    }
}

/// The directory of stub CLIs every launcher here resolves its agents against, made once.
fn the_stub_clis() -> &'static Path {
    static STUBS: OnceLock<tempfile::TempDir> = OnceLock::new();
    STUBS
        .get_or_init(|| {
            let dir = tempfile::tempdir().expect("stub dir");
            for name in ["claude", "agent", "codex", "oz", "tddy-tools"] {
                let path = dir.path().join(name);
                std::fs::write(&path, "#!/bin/sh\n").expect("write stub");
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                    .expect("chmod");
            }
            dir
        })
        .path()
}

/// The coding agents installed as a daemon has them, their binaries the stubs.
fn the_coding_agents() -> Arc<HostCodingAgents> {
    let tools = tempfile::tempdir().expect("an empty <tddyhome>/tools");
    let registry = load_agent_registry(&tddy_fs_testing::DiskFs, tools.path())
        .expect("the agent registry loads");
    let stub = |name: &str| {
        std::fs::canonicalize(the_stub_clis().join(name))
            .expect("stub path")
            .to_string_lossy()
            .into_owned()
    };
    let host = a_tool_host(std::sync::Arc::new(tddy_fs_testing::DiskFs))
        .with_envs(BTreeMap::from([
            ("TDDY_CLAUDE_BINARY".to_string(), stub("claude")),
            ("TDDY_CURSOR_AGENT".to_string(), stub("agent")),
            ("TDDY_CODEX_CLI".to_string(), stub("codex")),
            ("TDDY_OZ_CLI".to_string(), stub("oz")),
            ("TDDY_TOOLS_BINARY".to_string(), stub("tddy-tools")),
        ]))
        .build();
    Arc::new(HostCodingAgents::new(registry, Arc::new(host)))
}

/// A launcher wired for headless conversations, keeping their files under `data_dir`, with the coding
/// agents installed, whose provider route resolves to `route`.
fn a_headless_launcher(data_dir: &Path, route: Option<HarnessRoute>) -> DaemonCodingAgentLauncher {
    DaemonCodingAgentLauncher::with_identity(
        tddy_fs_testing::disk_fs(),
        the_daemons_own_identity(),
        Arc::new(move |_| Ok(route.clone())),
        Arc::new(|launch| {
            Ok((
                PathBuf::from(TDDY_TOOLS_PATH),
                vec![
                    (SESSION_TOKEN_ENV_NAME.to_string(), MINTED_TOKEN.to_string()),
                    (
                        "TDDY_REMOTE_SESSION_ID".to_string(),
                        launch.session_id.clone(),
                    ),
                ],
            ))
        }),
        the_coding_agents(),
    )
    .with_headless_wiring(a_daemon_config(), data_dir.to_path_buf())
}

/// The names in `dir`, empty when nothing was written there.
fn entries_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| {
                    entry
                        .expect("entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_headless_claude_runs_on_its_worktree_and_model_rendered_from_its_spec() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let launch = a_headless_launch("claude", worktree.path());

    // When
    let command = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect("the claude CLI is settled");

    // Then — the spec's renderer, the worktree and the model, the approvals routed to the tool server
    assert_eq!(
        (
            command.renderer.as_ref().map(|r| r.agent_id().to_string()),
            command.cwd.as_deref(),
            command.model.as_deref(),
            command.permission_prompt_tool.as_deref(),
        ),
        (
            Some("claude".to_string()),
            Some(worktree.path()),
            Some(MODEL),
            Some("mcp__tddy-tools__approval_prompt"),
        )
    );
    let server = command
        .mcp_server
        .expect("claude is handed the tool server");
    assert_eq!(
        (
            server.command,
            server.args,
            server
                .env
                .contains(&(SESSION_TOKEN_ENV_NAME.to_string(), MINTED_TOKEN.to_string())),
            server
                .env
                .contains(&(CONVERSATION_ID_ENV.to_string(), CONVERSATION.to_string())),
        ),
        (
            PathBuf::from(TDDY_TOOLS_PATH),
            vec![TDDY_TOOLS_MCP_ARG.to_string()],
            true,
            true
        )
    );
}

#[tokio::test]
async fn a_headless_conversation_without_an_id_is_refused_naming_the_harness() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let mut launch = a_headless_launch("claude", worktree.path());
    launch.conversation_id = None;

    // When
    let error = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect_err("a headless conversation names no id it was not given");

    // Then
    let message = error.to_string();
    assert!(
        message.contains("(claude)") && message.contains("conversation id"),
        "{message}"
    );
    assert!(
        entries_in(data_dir.path()).is_empty(),
        "nothing was written"
    );
}

#[tokio::test]
async fn a_managed_headless_claude_is_refused_as_it_always_was() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let mut launch = a_headless_launch("claude", worktree.path());
    launch.managed = true;

    // When
    let error = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect_err("a managed session keeps refusing a headless harness");

    // Then
    let message = error.to_string();
    assert!(message.contains("(claude)"), "{message}");
    assert!(
        entries_in(data_dir.path()).is_empty(),
        "nothing was written"
    );
}

#[tokio::test]
async fn a_headless_launch_for_another_os_user_is_refused_before_anything_is_written() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let mut launch = a_headless_launch("claude", worktree.path());
    launch.session_os_user = "no-such-user-for-headless-tests".to_string();

    // When
    let error = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect_err("a headless CLI does not run as another user");

    // Then
    assert!(error.to_string().contains("(claude)"), "{error}");
    assert!(
        entries_in(data_dir.path()).is_empty(),
        "nothing was written"
    );
}

#[tokio::test]
async fn a_headless_route_passes_its_environment_and_secret_to_the_cli() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let mut launch = a_headless_launch("claude", worktree.path());
    launch.def.provider_account = Some("meta".to_string());
    let route = HarnessRoute {
        env: vec![(
            "ANTHROPIC_BASE_URL".to_string(),
            "https://llm.example.internal".to_string(),
        )],
        secret_env: vec![(
            "ANTHROPIC_AUTH_TOKEN".to_string(),
            RouteSecret::new("sk-test-route-secret"),
        )],
        files: Vec::new(),
        args: vec!["--model".to_string(), MODEL.to_string()],
    };

    // When
    let command = a_headless_launcher(data_dir.path(), Some(route))
        .headless_command_for(&launch)
        .await
        .expect("the routed claude CLI is settled");

    // Then
    assert!(command.env.contains(&(
        "ANTHROPIC_BASE_URL".to_string(),
        "https://llm.example.internal".to_string()
    )));
    assert!(command.env.contains(&(
        "ANTHROPIC_AUTH_TOKEN".to_string(),
        "sk-test-route-secret".to_string()
    )));
}

#[tokio::test]
async fn a_route_that_needs_a_configuration_file_is_refused_for_a_headless_cli() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let mut launch = a_headless_launch("claude", worktree.path());
    launch.def.provider_account = Some("meta".to_string());
    let route = HarnessRoute {
        env: Vec::new(),
        secret_env: Vec::new(),
        files: vec![RouteFile {
            name: "opencode.json".to_string(),
            contents: "{}".to_string(),
        }],
        args: Vec::new(),
    };

    // When
    let error = a_headless_launcher(data_dir.path(), Some(route))
        .headless_command_for(&launch)
        .await
        .expect_err("a headless CLI reads no route file");

    // Then
    assert!(error.to_string().contains("configuration file"), "{error}");
    assert!(
        entries_in(data_dir.path()).is_empty(),
        "nothing was written"
    );
}

#[tokio::test]
async fn a_launcher_not_wired_for_headless_conversations_refuses_one() {
    // Given
    let worktree = tempfile::tempdir().expect("worktree");
    let launch = a_headless_launch("claude", worktree.path());
    let launcher = DaemonCodingAgentLauncher::with_identity(
        tddy_fs_testing::disk_fs(),
        the_daemons_own_identity(),
        Arc::new(|_| Ok(None)),
        Arc::new(|_| Err(SubagentError::from("the tool server is not reached"))),
        tddy_agent_launch::host_coding_agents::no_coding_agents(Arc::new(
            a_tool_host(tddy_fs_testing::disk_fs()).build(),
        )),
    );

    // When
    let error = launcher
        .headless_command_for(&launch)
        .await
        .expect_err("no headless wiring, no headless command");

    // Then
    assert!(
        error
            .to_string()
            .contains("no headless coding-agent wiring"),
        "{error}"
    );
}

#[tokio::test]
async fn cursor_is_rendered_from_its_spec_with_no_permission_prompt_tool() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = a_git_worktree();
    let launch = a_headless_launch("cursor", worktree.path());

    // When
    let command = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect("the cursor CLI is settled");

    // Then
    assert_eq!(
        (
            command.renderer.as_ref().map(|r| r.agent_id().to_string()),
            command.permission_prompt_tool,
        ),
        (Some("cursor".to_string()), None),
        "cursor has no permission-prompt tool to route approvals to"
    );
}

/// A git checkout to run a conversation's CLI in, as a clone-placed conversation's worktree is.
fn a_git_worktree() -> tempfile::TempDir {
    let worktree = tempfile::tempdir().expect("worktree");
    let status = tddy_git_exec::git_command()
        .expect("TDDY_GIT_BIN names a usable git")
        .arg("-C")
        .arg(worktree.path())
        .args(["init", "-q", "-b", "main"])
        .status()
        .expect("git init");
    assert!(status.success(), "git init");
    worktree
}

/// Whether git ignores `path` (relative to `worktree`).
fn git_ignores(worktree: &Path, path: &str) -> bool {
    tddy_git_exec::git_command()
        .expect("TDDY_GIT_BIN names a usable git")
        .arg("-C")
        .arg(worktree)
        .args(["check-ignore", "-q", path])
        .status()
        .expect("git check-ignore")
        .success()
}

#[tokio::test]
async fn a_headless_cursors_mcp_config_is_kept_out_of_git_before_its_turns_write_it() {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = a_git_worktree();
    let launch = a_headless_launch("cursor", worktree.path());

    // When
    a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect("the cursor CLI is settled");

    // Then the credential it will hold is ignored by git, so the agent cannot commit it
    assert!(
        git_ignores(worktree.path(), ".cursor/mcp.json"),
        "the worktree's .cursor/mcp.json is ignored by git"
    );
}

#[tokio::test]
async fn a_headless_cursor_refuses_a_worktree_that_already_has_a_cursor_mcp_config() {
    // Given a worktree with its own .cursor/mcp.json
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = a_git_worktree();
    std::fs::create_dir_all(worktree.path().join(".cursor")).expect(".cursor");
    std::fs::write(
        worktree.path().join(".cursor/mcp.json"),
        "{\"mcpServers\":{\"theirs\":{}}}",
    )
    .expect("the worktree's own config");
    let launch = a_headless_launch("cursor", worktree.path());

    // When
    let error = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect_err("the worktree's own MCP config is not overwritten");

    // Then
    assert!(error.to_string().contains(".cursor/mcp.json"), "{error}");
    assert_eq!(
        std::fs::read_to_string(worktree.path().join(".cursor/mcp.json")).expect("still there"),
        "{\"mcpServers\":{\"theirs\":{}}}"
    );
}

#[tokio::test]
async fn a_headless_codex_carries_tddy_tools_inline_with_its_variables_in_the_conversations_pointer(
) {
    // Given
    let data_dir = tempfile::tempdir().expect("data dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let launch = a_headless_launch("codex", worktree.path());

    // When
    let command = a_headless_launcher(data_dir.path(), None)
        .headless_command_for(&launch)
        .await
        .expect("the codex CLI is settled");

    // Then the server reaches codex inline with no environment, started in the conversation's
    // directory, naming its pointer file directly — and the agent's `PATH` carries the
    // conversation's wrapper first
    let server = command
        .mcp_server
        .clone()
        .expect("codex is handed its MCP server inline");
    let conversation_dir = data_dir.path().join(CONVERSATION);
    let pointer_file = conversation_dir.join("session.json");
    let pointer = tddy_core::session_pointer::read_session_pointer_on(
        &tddy_fs_testing::DiskFs,
        &pointer_file,
    )
    .expect("the pointer is readable")
    .map(|pointer| pointer.remote);
    let wrapper = conversation_dir.join("bin/tddy-tools");
    assert_eq!(
        (
            server.name,
            server.command,
            server.args,
            server.env,
            server.cwd,
            command.env,
            pointer,
            std::fs::read_to_string(&wrapper).expect("the wrapper is written"),
        ),
        (
            TDDY_TOOLS_SERVER.to_string(),
            PathBuf::from(TDDY_TOOLS_PATH),
            vec![
                "--session-file".to_string(),
                pointer_file.to_string_lossy().into_owned(),
                TDDY_TOOLS_MCP_ARG.to_string(),
            ],
            Vec::new(),
            Some(conversation_dir.clone()),
            vec![(
                "PATH".to_string(),
                conversation_dir.join("bin").to_string_lossy().into_owned(),
            )],
            Some(std::collections::BTreeMap::from([
                ("TDDY_REMOTE_SESSION_ID".to_string(), SESSION_ID.to_string()),
                (SESSION_TOKEN_ENV_NAME.to_string(), MINTED_TOKEN.to_string()),
                (CONVERSATION_ID_ENV.to_string(), CONVERSATION.to_string()),
            ])),
            format!(
                "#!/bin/sh\nexec '{}' --session-file '{}' \"$@\"\n",
                TDDY_TOOLS_PATH,
                pointer_file.display()
            ),
        )
    );
}

#[tokio::test]
async fn a_headless_plan_whose_mcp_config_cannot_be_written_leaves_no_approval_route() {
    // Given a data directory where the conversation's files cannot go: a file sits at its path
    let data_dir = tempfile::tempdir().expect("data dir");
    std::fs::write(data_dir.path().join(CONVERSATION), "in the way").expect("a file in the way");
    let worktree = tempfile::tempdir().expect("worktree");
    let launch = a_headless_launch("claude", worktree.path());
    let routes = Arc::new(ApprovalRoutes::default());

    // When
    a_headless_launcher(data_dir.path(), None)
        .with_approval_routes(Arc::clone(&routes))
        .headless_command_for(&launch)
        .await
        .expect_err("an MCP config that cannot be written refuses the launch");

    // Then no route was left for the conversation
    let refusal = routes
        .request(
            CONVERSATION,
            SESSION_ID,
            MINTED_TOKEN,
            "Bash",
            &serde_json::json!({ "command": "cargo test" }),
        )
        .await
        .expect_err("no approval is answered for a launch that failed");
    assert!(
        refusal.contains("is not open on this daemon"),
        "the route was never left behind: {refusal}"
    );
}

#[tokio::test]
async fn the_start_up_sweep_removes_what_this_daemon_planned_and_leaves_another_daemons_files() {
    // Given a data directory where this daemon planned a headless conversation, and another daemon
    // sharing the directory has one of its own
    let tddy_data_dir = tempfile::tempdir().expect("data dir");
    let headless = tddy_data_dir.path().join(HEADLESS_DIR);
    let worktree = tempfile::tempdir().expect("worktree");
    a_headless_launcher(&headless, None)
        .headless_command_for(&a_headless_launch("claude", worktree.path()))
        .await
        .expect("the claude CLI is settled");
    tddy_coding_subagent_headless_files::headless_files::claim_headless_conversation_dir_on(
        &tddy_fs_testing::DiskFs,
        &headless.join("conv-of-another-daemon"),
        "another-daemon",
    )
    .expect("another daemon's conversation");

    // When this daemon starts again, and sweeps
    let swept = sweep_headless_files_left_by_this_daemon(
        &tddy_fs_testing::disk_fs(),
        &a_daemon_config(),
        tddy_data_dir.path(),
    )
    .expect("the sweep succeeds");

    // Then its own conversation's files are gone, and the other daemon's are not
    assert_eq!(swept, vec![CONVERSATION.to_string()]);
    assert!(!headless.join(CONVERSATION).exists());
    assert!(headless.join("conv-of-another-daemon").exists());
}

#[tokio::test]
async fn a_headless_plan_tags_its_conversations_files_with_this_daemons_durable_id() {
    // Given a daemon configured with an instance id, and a per-run suffix on its routing id
    let headless = tempfile::tempdir().expect("headless dir");
    let worktree = tempfile::tempdir().expect("worktree");
    let config: DaemonConfig = serde_yaml::from_str(
        "users:\n  - github_user: u\n    os_user: u\n\
         daemon_instance_id: dev\ndaemon_instance_id_append_startup_timestamp: true\n",
    )
    .expect("daemon config should parse");
    let launcher = DaemonCodingAgentLauncher::with_identity(
        tddy_fs_testing::disk_fs(),
        the_daemons_own_identity(),
        Arc::new(|_| Ok(None)),
        Arc::new(|launch| {
            Ok((
                PathBuf::from(TDDY_TOOLS_PATH),
                vec![
                    (SESSION_TOKEN_ENV_NAME.to_string(), MINTED_TOKEN.to_string()),
                    (
                        "TDDY_REMOTE_SESSION_ID".to_string(),
                        launch.session_id.clone(),
                    ),
                ],
            ))
        }),
        the_coding_agents(),
    )
    .with_headless_wiring(config, headless.path().to_path_buf());

    // When
    launcher
        .headless_command_for(&a_headless_launch("claude", worktree.path()))
        .await
        .expect("the claude CLI is settled");

    // Then the tag is the id that survives a restart, not this run's routing id
    let owner = std::fs::read_to_string(
        headless
            .path()
            .join(CONVERSATION)
            .join(tddy_coding_subagent_headless_files::headless_files::HEADLESS_OWNER_FILE),
    )
    .expect("the conversation's files are tagged");
    assert_eq!(owner, "dev");
}
