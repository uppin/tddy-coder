//! The generic launch's claude/cursor steps (`#agent-tools 14/19`), each against the built-in spec
//! that declares the slot or capability it reads.

// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_actions::tool::{ResolvedTool, RunSection};
use tddy_coding_agent_specs::slots::RenderedSlots;
use tddy_coding_agent_specs::{builtin_specs, AgentEnvBase, CodingAgentSection, CodingAgentSpec};
use tddy_core::adapters::ConversationMintError;
use tddy_core::{HookCommandParams, SessionMetadata};
use tddy_rpc::Code;

use crate::cli_agent_steps::conversation::conversation_mint_refused;
use crate::cli_agent_steps::conversation::refuse_a_role_the_agent_cannot_hold;
use crate::cli_agent_steps::conversation::resumed_conversation;
use crate::cli_agent_steps::conversation::start_conversation;
use crate::cli_agent_steps::conversation::ConversationStart;
use crate::cli_agent_steps::conversation::ConversationTarget;
use crate::cli_agent_steps::conversation::LaunchConversation;
use crate::cli_agent_steps::host_launch_slots::render_host_launch_slots;
use crate::cli_agent_steps::host_launch_slots::write_slot_files_on_target;
use crate::cli_agent_steps::host_launch_slots::HostLaunchSlots;
use crate::harness_from_spec::HarnessLaunch;
use crate::spec_launch::HostAgent;

/// The built-in `id`'s embedded YAML.
fn the_builtin_yaml(id: &str) -> &'static str {
    let file_name = format!("/{id}.yaml");
    builtin_specs()
        .into_iter()
        .find(|(path, _)| path.ends_with(&file_name))
        .map(|(_, yaml)| yaml)
        .unwrap_or_else(|| panic!("{id}.yaml is built in"))
}

/// The coding-agent view of `yaml`.
fn the_spec_in(id: &str, yaml: &str) -> CodingAgentSpec {
    let file: serde_yaml::Value = serde_yaml::from_str(yaml).expect("the spec is YAML");
    let run: RunSection = serde_yaml::from_value(file["run"].clone()).expect("its run section");
    let agent: CodingAgentSection =
        serde_yaml::from_value(file["extensions"]["coding_agent"].clone())
            .expect("its coding_agent section");
    CodingAgentSpec {
        id: id.to_string(),
        run,
        agent,
    }
}

fn the_builtin(id: &str) -> CodingAgentSpec {
    the_spec_in(id, the_builtin_yaml(id))
}

/// `cursor.yaml` whose mint is bounded at `secs`, replacing any conversation line it declares.
fn cursor_minting_within(secs: u64) -> CodingAgentSpec {
    let yaml: String = the_builtin_yaml("cursor")
        .lines()
        .filter(|line| !line.trim_start().starts_with("conversation:"))
        .map(|line| format!("{line}\n"))
        .collect();
    let section = "  coding_agent:\n";
    let bounded = yaml.replacen(
        section,
        &format!(
            "{section}    conversation: {{ kind: minted, adapter: cursor-create-chat, mint_deadline_secs: {secs} }}\n"
        ),
        1,
    );
    the_spec_in("cursor", &bounded)
}

/// A stub `agent` in `dir` whose `create-chat` runs `body`.
fn a_stub_agent(dir: &Path, body: &str) -> PathBuf {
    let binary = dir.join("agent");
    std::fs::write(&binary, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    binary
}

fn a_recorded_session(session_id: &str) -> SessionMetadata {
    SessionMetadata {
        session_id: session_id.to_string(),
        ..tddy_session_split::service_util::starting_session_metadata(
            session_id,
            "a-project",
            "acme-cli",
        )
    }
}

#[tokio::test]
async fn a_daemon_session_id_conversation_starts_as_the_session_id() {
    // Given
    let worktree = tempfile::tempdir().unwrap();

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("claude"),
        binary: Path::new("/usr/local/bin/claude"),
        env_base: &AgentEnvBase::builtin(),
        worktree: worktree.path(),
        env: &[],
        session_id: "0190-claude",
        target: None,
        as_user: None,
    })
    .await
    .map_err(|status| status.message);

    // Then
    assert_eq!(
        conversation,
        Ok(LaunchConversation::SessionId("0190-claude".to_string()))
    );
}

#[tokio::test]
async fn a_minted_conversation_starts_as_the_id_its_adapter_mints() {
    // Given — a stub whose `create-chat` prints a bare chat id
    let bin = tempfile::tempdir().unwrap();
    let agent = a_stub_agent(bin.path(), "echo chat-0042");

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: &agent,
        env_base: &AgentEnvBase::builtin(),
        worktree: bin.path(),
        env: &[],
        session_id: "0190-cursor",
        target: None,
        as_user: None,
    })
    .await
    .map_err(|status| status.message);

    // Then
    assert_eq!(
        conversation,
        Ok(LaunchConversation::Minted("chat-0042".to_string()))
    );
}

#[tokio::test]
async fn a_mint_starts_from_the_base_set_of_the_daemons_environment_plus_its_launch_env() {
    // Given — a `create-chat` that names, in its chat id, whether it sees `HOME` (a base-set
    // variable this process holds) and the variable its launch set
    let bin = tempfile::tempdir().unwrap();
    let agent = a_stub_agent(
        bin.path(),
        r#"printf 'chat-%s-%s\n' "${HOME:+home}" "${GIT_AUTHOR_NAME:-none}""#,
    );

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: &agent,
        env_base: &AgentEnvBase::builtin(),
        worktree: bin.path(),
        env: &[("GIT_AUTHOR_NAME".to_string(), "dev".to_string())],
        session_id: "0190-cursor",
        target: None,
        as_user: None,
    })
    .await
    .map_err(|status| status.message);

    // Then
    assert_eq!(
        conversation,
        Ok(LaunchConversation::Minted("chat-home-dev".to_string()))
    );
}

#[tokio::test]
async fn a_minted_conversation_on_a_target_is_minted_through_its_shell() {
    // Given — a target whose shell answers `create-chat` with a bare chat id, and an agent whose
    // resolved binary is a path of this host that does not exist there
    let target = tddy_remote_shell::InMemoryShell::new("devbox");
    target.answers_when(|request| {
        request.command.contains("create-chat").then(|| {
            tddy_remote_shell::ExecOutput::succeeded("0b9e7c1a-2d4f-4a6b-8c3e-5f7a9b1d2e4c\n")
        })
    });
    let shell: std::sync::Arc<dyn tddy_remote_shell::RemoteShell> =
        std::sync::Arc::new(target.clone());
    let worktree = Path::new("/home/dev/.tddy/repos/app/.worktrees/s1");
    let host_binary = Path::new("/daemon-host/bin/agent");

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: host_binary,
        env_base: &AgentEnvBase::builtin(),
        worktree,
        env: &[],
        session_id: "0190-cursor",
        target: Some(ConversationTarget {
            shell: &shell,
            command: "agent",
        }),
        as_user: None,
    })
    .await
    .map_err(|status| status.message);

    // Then — the chat is the one the target minted
    assert_eq!(
        conversation,
        Ok(LaunchConversation::Minted(
            "0b9e7c1a-2d4f-4a6b-8c3e-5f7a9b1d2e4c".to_string()
        ))
    );

    // And it was minted by one command on the target: in the worktree there, by the agent's bare
    // name, never by the path of this host
    let commands = target.commands_run();
    let the_mint = commands.first().cloned().unwrap_or_default();
    assert_eq!(
        (
            commands.len(),
            the_mint.contains(&format!("cd '{}'", worktree.display())),
            the_mint.contains("agent"),
            the_mint.contains("create-chat"),
            the_mint.contains(&host_binary.display().to_string()),
        ),
        (1, true, true, true, false),
        "the command run on the target: {the_mint}"
    );
}

/// The chat a stub `create-chat` mints in the tests below: Cursor prints a UUID.
const CHAT_MINTED_AS_THE_USER: &str = "5d0c9a3e-7b1f-4e26-9a84-c3f2e1d0b7a6";

/// A shell of the session's OS user on this host that answers `create-chat` with
/// [`CHAT_MINTED_AS_THE_USER`] and records every command it is asked to run.
fn the_users_shell() -> tddy_remote_shell::InMemoryShell {
    let shell = tddy_remote_shell::InMemoryShell::new("os-user");
    shell.answers_when(|request| {
        request.command.contains("create-chat").then(|| {
            tddy_remote_shell::ExecOutput::succeeded(format!("{CHAT_MINTED_AS_THE_USER}\n"))
        })
    });
    shell
}

/// Where the session's agent is installed on a supervised host: in its user's own home, which
/// this daemon can neither search nor exec from (and which does not exist on the test's host).
const AGENT_IN_THE_USERS_HOME: &str = "/home/mantas/.local/bin/agent";

#[tokio::test]
async fn a_minted_conversation_on_a_supervised_host_is_minted_as_the_sessions_user() {
    // Given — a start on this host for a user this daemon may not run as, whose agent lives in
    // that user's home
    let users_shell = the_users_shell();
    let worktree = Path::new("/mnt/data/Code/app/.worktrees/session-3");

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: Path::new(AGENT_IN_THE_USERS_HOME),
        env_base: &AgentEnvBase::builtin(),
        worktree,
        env: &[],
        session_id: "0190-cursor",
        target: None,
        as_user: Some(&users_shell),
    })
    .await
    .map_err(|status| status.message);

    // Then — the chat is the one the user's own agent minted
    assert_eq!(
        conversation,
        Ok(LaunchConversation::Minted(
            CHAT_MINTED_AS_THE_USER.to_string()
        ))
    );
}

#[tokio::test]
async fn a_mint_as_the_sessions_user_runs_the_resolved_binary_in_the_worktree() {
    // Given
    let users_shell = the_users_shell();
    let worktree = Path::new("/mnt/data/Code/app/.worktrees/session-3");

    // When
    let _ = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: Path::new(AGENT_IN_THE_USERS_HOME),
        env_base: &AgentEnvBase::builtin(),
        worktree,
        env: &[],
        session_id: "0190-cursor",
        target: None,
        as_user: Some(&users_shell),
    })
    .await;

    // Then — one command, in the worktree, running the binary resolved for the user by its path
    let commands = users_shell.commands_run();
    let the_mint = commands.first().cloned().unwrap_or_default();
    assert_eq!(
        (
            commands.len(),
            the_mint.starts_with(&format!("cd '{}' && ", worktree.display())),
            the_mint.contains(&format!("'{AGENT_IN_THE_USERS_HOME}' 'create-chat'")),
        ),
        (1, true, true),
        "the command run as the session's user: {the_mint}"
    );
}

#[tokio::test]
async fn a_mint_as_the_sessions_user_sees_the_users_home_not_the_daemons() {
    // Given — this daemon's own HOME, which the agent's base set would otherwise carry
    let users_shell = the_users_shell();
    let daemons_home = std::env::var("HOME").expect("the test process has a HOME");

    // When
    let _ = start_conversation(ConversationStart {
        spec: &the_builtin("cursor"),
        binary: Path::new(AGENT_IN_THE_USERS_HOME),
        env_base: &AgentEnvBase::builtin(),
        worktree: Path::new("/mnt/data/Code/app/.worktrees/session-3"),
        env: &[("GIT_AUTHOR_NAME".to_string(), "dev".to_string())],
        session_id: "0190-cursor",
        target: None,
        as_user: Some(&users_shell),
    })
    .await;

    // Then — the agent's environment is set afresh: the user's HOME, the launch's own variables,
    // and nothing of this daemon's HOME
    let the_mint = users_shell
        .commands_run()
        .first()
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        (
            the_mint.contains("env -i HOME=\"$HOME\""),
            the_mint.contains("GIT_AUTHOR_NAME='dev'"),
            the_mint.contains(&format!("HOME='{daemons_home}'")),
        ),
        (true, true, false),
        "the command run as the session's user: {the_mint}"
    );
}

#[tokio::test]
async fn a_worktree_conversation_starts_with_nothing_to_bind() {
    // Given
    let worktree = tempfile::tempdir().unwrap();

    // When
    let conversation = start_conversation(ConversationStart {
        spec: &the_builtin("opencode"),
        binary: Path::new("/usr/local/bin/opencode"),
        env_base: &AgentEnvBase::builtin(),
        worktree: worktree.path(),
        env: &[],
        session_id: "0190-opencode",
        target: None,
        as_user: None,
    })
    .await
    .map_err(|status| status.message);

    // Then
    assert_eq!(conversation, Ok(LaunchConversation::Worktree));
}

#[tokio::test]
async fn a_mint_past_its_deadline_refuses_the_start_naming_the_agent_the_adapter_and_the_deadline()
{
    // Given — a mint bounded at one second, and a `create-chat` that never answers
    let bin = tempfile::tempdir().unwrap();
    let agent = a_stub_agent(bin.path(), "exec /bin/sleep 3600");

    // When
    let refused = start_conversation(ConversationStart {
        spec: &cursor_minting_within(1),
        binary: &agent,
        env_base: &AgentEnvBase::builtin(),
        worktree: bin.path(),
        env: &[],
        session_id: "0190-cursor",
        target: None,
        as_user: None,
    })
    .await
    .map_err(|status| (status.code, status.message));

    // Then
    assert_eq!(
        refused,
        Err((
            Code::DeadlineExceeded,
            "cursor could not mint its conversation with cursor-create-chat: no conversation id \
             within 1s; the mint was killed"
                .to_string()
        ))
    );
}

#[test]
fn a_resume_binds_the_conversation_its_session_recorded() {
    // Given
    let claude = a_recorded_session("0190-claude");
    let cursor = SessionMetadata {
        cursor_chat_id: Some("chat-0042".to_string()),
        ..a_recorded_session("0190-cursor")
    };
    let warp = SessionMetadata {
        harness_resume_token: Some("tok-123".to_string()),
        ..a_recorded_session("0190-warp")
    };

    // When
    let resumed = (
        resumed_conversation(&the_builtin("claude"), &claude).map_err(|s| s.message),
        resumed_conversation(&the_builtin("cursor"), &cursor).map_err(|s| s.message),
        resumed_conversation(&the_builtin("warp"), &warp).map_err(|s| s.message),
        resumed_conversation(&the_builtin("opencode"), &claude).map_err(|s| s.message),
    );

    // Then
    assert_eq!(
        resumed,
        (
            Ok(LaunchConversation::SessionId("0190-claude".to_string())),
            Ok(LaunchConversation::Minted("chat-0042".to_string())),
            Ok(LaunchConversation::ResumeToken(Some("tok-123".to_string()))),
            Ok(LaunchConversation::Worktree),
        )
    );
}

#[test]
fn a_resume_binds_the_conversation_the_agent_rotated_to() {
    // Given a claude session whose agent ran `/clear` once (`#orchestrators` 6/11)
    let cleared = SessionMetadata {
        agent_conversations: vec![
            tddy_core::AgentConversation {
                id: "0190-claude".to_string(),
                started_at_unix_ms: 1_762_771_200_000,
                reason: tddy_core::AgentConversationReason::Start,
            },
            tddy_core::AgentConversation {
                id: "c-after-clear".to_string(),
                started_at_unix_ms: 1_762_771_260_000,
                reason: tddy_core::AgentConversationReason::Rotate,
            },
        ],
        ..a_recorded_session("0190-claude")
    };

    // When
    let resumed = resumed_conversation(&the_builtin("claude"), &cleared).map_err(|s| s.message);

    // Then
    assert_eq!(
        resumed,
        Ok(LaunchConversation::SessionId("c-after-clear".to_string()))
    );
}

#[test]
fn a_conversation_binds_its_own_template_parameter_and_records_only_a_minted_id() {
    // Given
    let session = LaunchConversation::SessionId("0190-claude".to_string());
    let minted = LaunchConversation::Minted("chat-0042".to_string());
    let token = LaunchConversation::ResumeToken(Some("tok-123".to_string()));

    // When
    let bound = (
        session.bound(HarnessLaunch::default()),
        minted.bound(HarnessLaunch::default()),
        token.bound(HarnessLaunch::default()),
        LaunchConversation::Worktree.bound(HarnessLaunch::default()),
    );
    let recorded = (session.recorded_chat_id(), minted.recorded_chat_id());

    // Then
    assert_eq!(
        (bound, recorded),
        (
            (
                HarnessLaunch {
                    session_id: Some("0190-claude"),
                    ..HarnessLaunch::default()
                },
                HarnessLaunch {
                    chat_id: Some("chat-0042"),
                    ..HarnessLaunch::default()
                },
                HarnessLaunch {
                    resume_token: Some("tok-123"),
                    ..HarnessLaunch::default()
                },
                HarnessLaunch::default(),
            ),
            (None, Some("chat-0042")),
        )
    );
}

#[test]
fn a_mint_that_failed_rather_than_timed_out_is_refused_failed_precondition() {
    // When
    let refused = conversation_mint_refused(
        "acme",
        "cursor-create-chat",
        &ConversationMintError::Failed("`agent create-chat` exited with 1: not logged in".into()),
    );

    // Then
    assert_eq!(
        (refused.code, refused.message),
        (
            Code::FailedPrecondition,
            "acme could not mint its conversation with cursor-create-chat: `agent create-chat` \
             exited with 1: not logged in"
                .to_string()
        )
    );
}

#[test]
fn a_project_home_main_is_held_only_by_an_agent_declaring_project_home_main() {
    // When
    let held = (
        refuse_a_role_the_agent_cannot_hold(
            &the_builtin("claude"),
            tddy_core::session_metadata::PROJECT_HOME_ROLE,
        )
        .map_err(|s| (s.code, s.message)),
        refuse_a_role_the_agent_cannot_hold(
            &the_builtin("opencode"),
            tddy_core::session_metadata::PROJECT_HOME_ROLE,
        )
        .map_err(|s| (s.code, s.message)),
        refuse_a_role_the_agent_cannot_hold(&the_builtin("opencode"), "")
            .map_err(|s| (s.code, s.message)),
    );

    // Then
    assert_eq!(
        held,
        (
            Ok(()),
            Err((
                Code::FailedPrecondition,
                "opencode cannot run a project's main: its spec declares no project_home_main"
                    .to_string()
            )),
            Ok(()),
        )
    );
}

fn resolved(id: &str) -> ResolvedTool {
    ResolvedTool {
        id: id.to_string(),
        command: id.to_string(),
        binary: PathBuf::from(format!("/usr/local/bin/{id}")),
        reads: Vec::new(),
        network: Default::default(),
    }
}

#[test]
fn a_host_launch_of_an_agent_declaring_hooks_renders_its_hooks_file_and_appended_prompt() {
    // Given — claude.yaml, a session's hooks and a recipe prompt file
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();
    let prompt = session_dir.path().join("recipe-prompt.md");
    let agent = HostAgent {
        spec: the_builtin("claude"),
        tool: resolved("claude"),
        deps: Vec::new(),
        env_base: tddy_coding_agent_specs::AgentEnvBase::builtin(),
    };
    let hooks = HookCommandParams {
        tddy_tools_path: "/usr/local/bin/tddy-tools",
        daemon_url: "http://127.0.0.1:8899",
        session_id: "0190-claude",
        os_user: "dev",
        hook_token: "a-hook-token",
        daemon_socket: None,
        answer_wait_secs: 120,
        remote_log: None,
        route_env: &[],
        orchestrator_guard: false,
    };

    // When
    let rendered = render_host_launch_slots(
        &agent,
        worktree.path(),
        session_dir.path(),
        HostLaunchSlots {
            hooks: Some(hooks),
            system_prompt_file: Some(&prompt),
            ..HostLaunchSlots::default()
        },
    )
    .map(|slots| {
        (
            slots.argv_extra,
            slots
                .files
                .into_iter()
                .map(|(path, _)| path)
                .collect::<Vec<_>>(),
        )
    })
    .map_err(|s| s.message);

    // Then — the session's own hooks file, loaded by name beside the appended prompt
    let hooks_file = worktree
        .path()
        .join(".tddy/hooks/0190-claude/claude-settings.json");
    assert_eq!(
        rendered,
        Ok((
            vec![
                "--append-system-prompt-file".to_string(),
                prompt.to_string_lossy().into_owned(),
                "--settings".to_string(),
                hooks_file.to_string_lossy().into_owned(),
            ],
            vec![hooks_file],
        ))
    );
}

#[tokio::test]
async fn a_local_checkouts_slot_files_are_left_for_the_local_write() {
    // Given
    let mut slots = RenderedSlots {
        files: vec![(
            PathBuf::from("/w/.tddy/hooks/s1/claude-settings.json"),
            b"{}".to_vec(),
        )],
        ..RenderedSlots::default()
    };
    let before = slots.clone();

    // When
    let written = write_slot_files_on_target(&mut slots, None, None)
        .await
        .map_err(|s| s.message);

    // Then
    assert_eq!((written, slots), (Ok(()), before));
}

/// `spec`'s session wiring as a child of `orchestrator`, on a target when `on_target`, with its
/// session directory in `dir`.
fn wired_as_a_child_of(
    dir: &tempfile::TempDir,
    spec: &CodingAgentSpec,
    orchestrator: &str,
    on_target: bool,
) -> crate::cli_agent_steps::SessionWiring {
    let reports_to = crate::back_channel::ReportsTo {
        orchestrator_session_id: orchestrator.to_string(),
        orchestrator_agent: None,
    };
    crate::cli_agent_steps::wire_session_agent(crate::cli_agent_steps::SessionWiringInputs {
        fs: &tddy_fs::DiskFs,
        spec,
        tddy_tools_path: "/usr/bin/tddy-tools",
        config: &tddy_daemon_kernel::config::DaemonConfig::default(),
        tddy_data_dir: dir.path(),
        agent_tool_socket: &dir.path().join("agent-tools.sock"),
        os_user: "dev",
        session_id: "child-session",
        session_dir: dir.path(),
        worktree: dir.path(),
        managed: None,
        role: crate::project_home_launch::StartRole::ordinary(),
        session_tool_token: None,
        github_credential_handler: None,
        ssh_key_handler: None,
        reports_to: Some(&reports_to),
        on_target,
    })
    .expect("the child is wired")
}

#[test]
fn a_codex_child_on_a_target_reports_with_tddy_tools_send_in_its_first_prompt() {
    // Given Codex, which installs no hooks and has no system-prompt slot
    let codex = the_builtin("codex");

    // When it is wired as a child of an orchestrator on a target
    let dir = tempfile::tempdir().unwrap();
    let wiring = wired_as_a_child_of(&dir, &codex, "the-orchestrator", true);

    // Then it is still given a hook token, so the shim's hook line is followed
    wiring
        .hooks
        .as_ref()
        .expect("a hook token is minted for the child's hook log");
    // And its first prompt tells it to send with the target's tddy-tools shim — the
    // hook log is the shim's business, never named in the agent's guidance
    let guidance = wiring
        .first_prompt_guidance
        .expect("the guidance rides the first prompt");
    assert!(
        guidance.contains("tddy-tools send --to the-orchestrator"),
        "guidance: {guidance}"
    );
    assert!(
        !guidance.contains(tddy_core::REMOTE_HOOK_LOG),
        "guidance: {guidance}"
    );
}

#[test]
fn a_codex_session_gets_a_hook_token_and_own_session_pointer_without_notify_prompt() {
    // Given Codex, which declares neither hooks nor operator_notify
    let codex = the_builtin("codex");
    let dir = tempfile::tempdir().unwrap();
    let agent_tool_socket = dir.path().join("agent-tools.sock");

    // When it is wired as an ordinary local CLI session
    let wiring =
        crate::cli_agent_steps::wire_session_agent(crate::cli_agent_steps::SessionWiringInputs {
            fs: &tddy_fs::DiskFs,
            spec: &codex,
            tddy_tools_path: "/usr/bin/tddy-tools",
            config: &tddy_daemon_kernel::config::DaemonConfig::default(),
            tddy_data_dir: dir.path(),
            agent_tool_socket: &agent_tool_socket,
            os_user: "dev",
            session_id: "codex-local-1",
            session_dir: dir.path(),
            worktree: dir.path(),
            managed: None,
            role: crate::project_home_launch::StartRole::ordinary(),
            session_tool_token: None,
            github_credential_handler: None,
            ssh_key_handler: None,
            reports_to: None,
            on_target: false,
        })
        .expect("a local codex session wires cleanly");

    // Then it receives a hook token and a session pointer carrying its own-session daemon
    // credentials (so tddy-tools git-ssh can call SettleOwnSshKey), without writing an
    // operator-notify system prompt
    let hook_token = wiring
        .hooks
        .as_ref()
        .map(|hooks| hooks.hook_token.clone())
        .expect("a local codex session mints a hook token for SettleOwnSshKey");
    assert!(!hook_token.is_empty());
    let pointer = wiring
        .session_pointer
        .expect("a local codex session writes a session pointer with its own-session credentials");
    assert_eq!(
        pointer.notify.get("TDDY_SESSION_ID").map(String::as_str),
        Some("codex-local-1")
    );
    assert_eq!(
        pointer.notify.get("TDDY_OS_USER").map(String::as_str),
        Some("dev")
    );
    assert_eq!(
        pointer.notify.get("TDDY_HOOK_TOKEN").map(String::as_str),
        Some(hook_token.as_str())
    );
    assert_eq!(
        pointer.notify.get("TDDY_DAEMON_SOCKET").map(String::as_str),
        Some(agent_tool_socket.to_string_lossy().as_ref())
    );
    assert_eq!(wiring.system_prompt_file, None);
}

#[test]
fn a_claude_childs_guidance_is_in_its_system_prompt_not_its_first_prompt() {
    // Given Claude, whose operator-notify system prompt carries the guidance
    let claude = the_builtin("claude");

    // When it is wired as a child of an orchestrator on this host
    let dir = tempfile::tempdir().unwrap();
    let wiring = wired_as_a_child_of(&dir, &claude, "the-orchestrator", false);

    // Then its first prompt is not prefixed
    assert_eq!(wiring.first_prompt_guidance, None);
    // And its system prompt names its orchestrator
    let prompt = std::fs::read_to_string(
        wiring
            .system_prompt_file
            .expect("an operator-notify system prompt"),
    )
    .unwrap();
    assert!(prompt.contains("the-orchestrator"), "prompt: {prompt}");
}

#[test]
fn a_first_prompt_is_the_guidance_ahead_of_the_task_or_either_alone() {
    assert_eq!(
        crate::back_channel::first_prompt_with(None, "Fix it"),
        "Fix it"
    );
    assert_eq!(
        crate::back_channel::first_prompt_with(Some("Report back.\n"), ""),
        "Report back."
    );
    assert_eq!(
        crate::back_channel::first_prompt_with(Some("Report back."), "Fix it"),
        "Report back.\n\n## Your task\n\nFix it"
    );
}

#[test]
fn antigravity_carry_on_the_tool_server_registers_mcp_for_overlay_dir() {
    // Given an Antigravity spec declaring `mcp: { kind: overlay-dir }`, an empty toolset, and TDDY_* env
    let spec = the_builtin("antigravity");
    let mut toolset = crate::spec_launch::AgentToolset::default();
    let session_dir = tempfile::tempdir().expect("tempdir");
    let tool_server_env = vec![
        (
            "TDDY_SOCKET".to_string(),
            "/tmp/tddy-overlay.sock".to_string(),
        ),
        (
            "TDDY_SESSION_ID".to_string(),
            "sess-agy-overlay".to_string(),
        ),
    ];

    // When `carry_on_the_tool_server` wires the managed MCP server
    super::carry_on_the_tool_server(
        &spec,
        &mut toolset,
        tool_server_env,
        "/opt/tddy/tddy-tools",
        session_dir.path(),
    );

    // Then `toolset.mcp` carries `tddy-tools --mcp` with the TDDY_* environment variables
    let registration = toolset
        .mcp
        .expect("OverlayDir spec must register tddy-tools MCP server");
    assert_eq!(registration.server.name, "tddy-tools");
    assert_eq!(
        registration.server.command,
        PathBuf::from("/opt/tddy/tddy-tools")
    );
    assert_eq!(registration.server.args, vec!["--mcp".to_string()]);
    assert_eq!(
        registration
            .server
            .env
            .get("TDDY_SOCKET")
            .map(String::as_str),
        Some("/tmp/tddy-overlay.sock")
    );
    assert_eq!(
        registration
            .server
            .env
            .get("TDDY_SESSION_ID")
            .map(String::as_str),
        Some("sess-agy-overlay")
    );
}

#[tokio::test]
async fn a_supervised_host_launchs_slot_files_are_written_by_the_sessions_user() {
    // Given the slot files of a launch on this host, for a user this daemon may not act as
    let users_shell = the_users_shell();
    let mcp_config = PathBuf::from("/mnt/data/Code/app/.worktrees/session-3/.cursor/mcp.json");
    let mut slots = RenderedSlots {
        files: vec![(mcp_config.clone(), b"{\"mcpServers\":{}}".to_vec())],
        ..RenderedSlots::default()
    };

    // When they are written
    let written = write_slot_files_on_target(&mut slots, None, Some(&users_shell))
        .await
        .map_err(|status| status.message);

    // Then the user's shell wrote them, and none is left for this daemon to write itself
    assert_eq!(
        (
            written,
            users_shell.file(&mcp_config.to_string_lossy()),
            slots.files.len(),
        ),
        (Ok(()), Some(b"{\"mcpServers\":{}}".to_vec()), 0)
    );
}

/// A daemon that runs as an unprivileged account of its own (`tddy-supervisor`'s child), minting
/// the chat of a session whose user keeps the agent in a home that account cannot search. Linux
/// only, and only as root: the daemon's account is taken per thread with `setfsuid`.
#[cfg(target_os = "linux")]
mod a_supervised_daemon_minting_for_a_user_whose_home_it_cannot_search {
    use super::*;
    use std::ffi::CString;
    use std::os::unix::fs::PermissionsExt as _;

    /// The session's user, who owns the agent and the worktree.
    const THE_SESSIONS_USER: &str = "nobody";
    /// The account the daemon runs as.
    const THE_DAEMONS_ACCOUNT: &str = "daemon";

    fn is_root() -> bool {
        // SAFETY: reads this process's own effective uid.
        unsafe { libc::geteuid() == 0 }
    }

    /// `name`'s uid and gid, from the password database.
    fn ids_of(name: &str) -> (libc::uid_t, libc::gid_t) {
        let name = CString::new(name).unwrap();
        // SAFETY: `name` is a valid C string; the returned entry is read before the next call.
        let entry = unsafe { libc::getpwnam(name.as_ptr()) };
        assert!(!entry.is_null(), "the account exists");
        // SAFETY: non-null, checked above.
        unsafe { ((*entry).pw_uid, (*entry).pw_gid) }
    }

    fn chown(path: &Path, (uid, gid): (libc::uid_t, libc::gid_t)) {
        std::os::unix::fs::chown(path, Some(uid), Some(gid)).unwrap();
    }

    /// `run` on this thread with the daemon's account as its filesystem identity, then root again.
    fn as_the_daemons_account<T>(run: impl FnOnce() -> T) -> T {
        let (uid, gid) = ids_of(THE_DAEMONS_ACCOUNT);
        // SAFETY: per-thread filesystem identity changes, undone below.
        unsafe {
            libc::setfsgid(gid);
            libc::setfsuid(uid);
        }
        let result = run();
        // SAFETY: as above.
        unsafe {
            libc::setfsuid(0);
            libc::setfsgid(0);
        }
        result
    }

    /// The user's 0700 home holding a stub `agent` that mints [`CHAT_MINTED_AS_THE_USER`], and a
    /// worktree of theirs: `(root, agent, worktree)`.
    fn the_users_home_and_worktree() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        let user = ids_of(THE_SESSIONS_USER);
        let home = root.path().join("home");
        let bin = home.join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let agent = a_stub_agent(
            &bin,
            &format!("[ \"$1\" = create-chat ] && echo {CHAT_MINTED_AS_THE_USER}"),
        );
        for path in [&home, &home.join(".local"), &bin, &agent] {
            chown(path, user);
        }
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
        let worktree = root.path().join("worktree");
        std::fs::create_dir(&worktree).unwrap();
        chown(&worktree, user);
        (root, agent, worktree)
    }

    #[test]
    fn mints_the_chat_as_the_sessions_user() {
        if !is_root() {
            return;
        }
        // Given — the user's agent in a home the daemon's account cannot search, and that user's
        // shell on this host
        let (_root, agent, worktree) = the_users_home_and_worktree();
        let users_shell = tddy_spawn::os_user_shell::OsUserShell::new(
            THE_SESSIONS_USER,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        // When — the daemon's account starts the session
        let conversation = as_the_daemons_account(|| {
            runtime.block_on(start_conversation(ConversationStart {
                spec: &the_builtin("cursor"),
                binary: &agent,
                env_base: &AgentEnvBase::builtin(),
                worktree: &worktree,
                env: &[],
                session_id: "0190-cursor",
                target: None,
                as_user: Some(&users_shell),
            }))
        })
        .map_err(|status| status.message);

        // Then
        assert_eq!(
            conversation,
            Ok(LaunchConversation::Minted(
                CHAT_MINTED_AS_THE_USER.to_string()
            ))
        );
    }
}
