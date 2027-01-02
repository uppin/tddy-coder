//! The engine behind the `ProjectHomeTools` port: one call of each family of a main's tools reaches
//! that family, through the ports `session_tools()` gives a host.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use tddy_git_exec_contract::GitProgram;
use tddy_task_terminal::TextGrid;
use tddy_tool_engine_api::api::automation::AutomationToolPort;
use tddy_tool_engine_api::api::follow::{SessionActivity, ToolCallBodies, TranscriptItem};
use tddy_tool_engine_api::api::metrics::MetricsToolPort;
use tddy_tool_engine_api::api::project_home::{
    ListProjectSessionsResult, ListedSession, ProjectHomePort, RefreshQueued, TerminationAnswer,
    WorktreeEntry,
};
use tddy_tool_engine_api::api::project_home_answer::ProjectHomeAnswerPort;
use tddy_tool_engine_api::api::project_home_inbox::ProjectHomeInboxPort;
use tddy_tool_engine_api::api::project_home_lifecycle::ProjectHomeLifecyclePort;
use tddy_tool_engine_api::api::project_home_notify::ProjectHomeNotifyPort;
use tddy_tool_engine_api::api::project_home_terminal::ProjectHomeTerminalPort;
use tddy_tool_engine_api::api::project_home_tools::HomeToolCall;
use tddy_tool_engine_api::api::project_home_turn::ProjectHomeTurnPort;
use tddy_tool_engine_api::api::project_home_watch::{
    ProjectHomeWatchPort, ProjectHomeWatchStreamPort,
};
use tddy_tool_engine_api::api::start_ledger::{StartHandle, StartLedgerRecord};
use tddy_tool_engine_api::api::start_options::{StartOptions, StartOptionsQuery};
use tddy_tool_engine_api::api::start_session_args::StartSessionArgs;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::session_git_ops::{GitOp, GitOpError, GitOpOutcome, PushIdentity};
use tddy_worktree_service_rules::session_target::{HomeCaller, SessionTarget, TargetRecord};

const NO_GIT: &str = "git does not resolve on this host";

/// A host that knows one child session and answers each family with that family's own refusal.
struct AHost {
    git_resolves: bool,
}

impl ProjectHomeAnswerPort for AHost {}
impl ProjectHomeInboxPort for AHost {}
impl ProjectHomeLifecyclePort for AHost {}
impl ProjectHomeNotifyPort for AHost {}
impl ProjectHomeTurnPort for AHost {}
impl AutomationToolPort for AHost {}
impl MetricsToolPort for AHost {}

#[async_trait]
impl ProjectHomeWatchPort for AHost {
    async fn list_watches(&self, _: &HomeCaller) -> Result<Value, String> {
        Err("the watch family".to_string())
    }
}

#[async_trait]
impl ProjectHomeWatchStreamPort for AHost {
    async fn list_waits(&self, _: &HomeCaller) -> Result<Value, String> {
        Err("the watch stream family".to_string())
    }
}

#[async_trait]
impl ProjectHomeTerminalPort for AHost {
    async fn read_terminal(&self, _: &SessionTarget) -> anyhow::Result<TextGrid> {
        anyhow::bail!("the terminal family")
    }
    async fn claim_terminal(&self, _: &SessionTarget, _: &str) -> Result<(), String> {
        Err("the terminal family".to_string())
    }
    async fn send_keys(&self, _: &SessionTarget, _: &str, _: Vec<u8>) -> Result<(), String> {
        Err("the terminal family".to_string())
    }
}

#[async_trait]
impl ProjectHomePort for AHost {
    fn git_program(&self) -> anyhow::Result<GitProgram> {
        if !self.git_resolves {
            anyhow::bail!(NO_GIT)
        }
        Ok(tddy_workspace_bins::git_stub::git_program())
    }

    fn worktree_files(&self) -> anyhow::Result<Arc<dyn WorktreeFiles>> {
        anyhow::bail!("this host reads no worktree")
    }

    async fn run_git_op(
        &self,
        _: SessionTarget,
        _: GitOp,
        _: PushIdentity,
    ) -> Result<GitOpOutcome, GitOpError> {
        panic!("run_git_op: this suite runs no git operation")
    }

    async fn target_records(&self) -> anyhow::Result<Vec<TargetRecord>> {
        Ok(vec![TargetRecord {
            session_id: "child".to_string(),
            project_id: "proj-a".to_string(),
            worktree: Some(PathBuf::from("/worktrees/child")),
            branch: "feature/child".to_string(),
            base_ref: "origin/main".to_string(),
            is_active: true,
            codebase: None,
        }])
    }
    async fn list_sessions(&self, _: &str, _: &str) -> anyhow::Result<Vec<ListedSession>> {
        anyhow::bail!("the project-home family")
    }
    async fn list_peer_sessions(&self, _: &str, _: &str) -> ListProjectSessionsResult {
        ListProjectSessionsResult {
            sessions: Vec::new(),
            unreachable_hosts: Vec::new(),
        }
    }
    async fn start_session(
        &self,
        _: &str,
        _: &str,
        _: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        anyhow::bail!("not used by this suite")
    }
    async fn get_session_start(&self, _: &str, _: &str) -> anyhow::Result<StartLedgerRecord> {
        anyhow::bail!("not used by this suite")
    }
    async fn cancel_session_start(&self, _: &str, _: &str) -> anyhow::Result<()> {
        anyhow::bail!("not used by this suite")
    }
    async fn push_identity(&self, _: &SessionTarget) -> anyhow::Result<PushIdentity> {
        anyhow::bail!("not used by this suite")
    }
    async fn list_worktrees(&self, _: &str) -> anyhow::Result<Vec<WorktreeEntry>> {
        anyhow::bail!("not used by this suite")
    }
    async fn session_activity(&self, _: &SessionTarget) -> anyhow::Result<SessionActivity> {
        anyhow::bail!("not used by this suite")
    }
    async fn session_transcript(&self, _: &SessionTarget) -> anyhow::Result<Vec<TranscriptItem>> {
        anyhow::bail!("not used by this suite")
    }
    async fn session_tool_call(
        &self,
        _: &SessionTarget,
        _: &str,
    ) -> anyhow::Result<Option<ToolCallBodies>> {
        anyhow::bail!("not used by this suite")
    }
    async fn start_options(&self, _: &str, _: StartOptionsQuery) -> anyhow::Result<StartOptions> {
        anyhow::bail!("not used by this suite")
    }
    async fn terminate_session(&self, _: &SessionTarget) -> anyhow::Result<TerminationAnswer> {
        anyhow::bail!("not used by this suite")
    }
    async fn refresh_worktree_disk_usage(
        &self,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<RefreshQueued> {
        anyhow::bail!("not used by this suite")
    }
}

/// `tool` called by the project's main with `args`, against `host`.
async fn call(host: &AHost, tool: &str, args: Value) -> ToolOutcome {
    let fs: Arc<dyn tddy_fs_contract::Fs> = tddy_fs_testing::disk_fs();
    let home = HomeCaller {
        session_id: "main-session".to_string(),
        project_id: "proj-a".to_string(),
    };
    tddy_tool_engine::session_tools()
        .project_home
        .execute(
            host,
            HomeToolCall {
                fs: &fs,
                home: &home,
                tool_name: tool,
                args_json: &args.to_string(),
            },
        )
        .await
}

#[tokio::test]
async fn one_call_of_each_family_reaches_that_family() {
    // Given a host that answers each family with its own refusal
    let host = AHost { git_resolves: true };

    // Then each call is refused in its family's words
    for (tool, args, refusal) in [
        (
            "NotifyOperator",
            json!({ "title": "Done", "body_markdown": "All of it." }),
            "this host publishes no operator notifications",
        ),
        (
            "AnswerSessionPermission",
            json!({ "session_id": "child", "request_id": "r1", "option_id": "allow_once" }),
            "this host serves no permission answers",
        ),
        (
            "ReadProjectNotifications",
            json!({}),
            "this host keeps no project notification log",
        ),
        ("ListSessionWaits", json!({}), "the watch stream family"),
        ("ListSessionWatches", json!({}), "the watch family"),
        (
            "ListAutomations",
            json!({}),
            "this host keeps no automations",
        ),
        (
            "ListMetricSeries",
            json!({}),
            "this host records no metrics",
        ),
        (
            "SendSessionMessage",
            json!({ "session_id": "child", "text": "go on" }),
            "this host delivers no session messages",
        ),
        (
            "SetSessionMark",
            json!({ "session_id": "child", "mark": "done" }),
            "this host marks, deletes and clears nothing",
        ),
        (
            "ReadSessionTerminal",
            json!({ "session_id": "child" }),
            "the terminal family",
        ),
        ("ListProjectSessions", json!({}), "the project-home family"),
    ] {
        let outcome = call(&host, tool, args).await;

        assert!(
            outcome.is_error && outcome.error_message.contains(refusal),
            "{tool}: {}",
            outcome.error_message
        );
    }
}

#[tokio::test]
async fn a_git_that_does_not_resolve_is_the_calls_error() {
    // Given a host whose git does not resolve
    let host = AHost {
        git_resolves: false,
    };

    // When a main lists the project's sessions
    let outcome = call(&host, "ListProjectSessions", json!({})).await;

    // Then the error is the resolver's, in the result and beside it
    assert_eq!(
        (
            outcome.is_error,
            outcome.error_message.as_str(),
            outcome.result_json.as_str(),
        ),
        (
            true,
            NO_GIT,
            json!({ "error": NO_GIT }).to_string().as_str()
        )
    );
}
