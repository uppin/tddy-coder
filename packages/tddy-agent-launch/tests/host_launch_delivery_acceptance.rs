//! End-to-end message delivery over the target shim (#host-launch 4/5): a shim
//! `send` reaches the orchestrator through the daemon's hook following with the
//! same message_id, and a message for the child lands in the worktree file its
//! `monitor` prints. Feature: docs/dev/1-WIP/2026-12-13-host-launch-tools-shim-prd.md

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_agent_launch::back_channel::RemoteMessage;
use tddy_agent_launch::remote_hook_follower::{
    ActivityHookSink, HookDeliveryError, HookLine, HookReportDelivery, HookSink as _,
};
use tddy_agent_launch::target_messages::TargetInboxSubscriber;
use tddy_remote_shell::LocalShell;
use tddy_service::proto::activity::{
    AwaitQuestionAnswerRequest, AwaitQuestionAnswerResponse, ReportAgentActivityRequest,
    ReportSessionStatusRequest, ReportSessionStatusResponse,
};

const CHILD: &str = "child-session";
const ORCHESTRATOR: &str = "orchestrator-1";
const HOOK_TOKEN: &str = "hook-token-1";

/// The daemon end of the followed hook log, recording what it is asked to post.
#[derive(Default)]
struct ARecordingDaemon {
    posted: Mutex<Vec<RemoteMessage>>,
}

#[async_trait]
impl HookReportDelivery for ARecordingDaemon {
    async fn report_session_status(
        &self,
        _request: ReportSessionStatusRequest,
    ) -> Result<ReportSessionStatusResponse, HookDeliveryError> {
        Ok(ReportSessionStatusResponse::default())
    }
    async fn await_question_answer(
        &self,
        _request: AwaitQuestionAnswerRequest,
    ) -> Result<AwaitQuestionAnswerResponse, HookDeliveryError> {
        Ok(AwaitQuestionAnswerResponse::default())
    }
    async fn report_agent_activity(
        &self,
        _request: ReportAgentActivityRequest,
    ) -> Result<(), HookDeliveryError> {
        Ok(())
    }
    async fn post_message_to_orchestrator(
        &self,
        message: RemoteMessage,
    ) -> Result<(), HookDeliveryError> {
        self.posted.lock().unwrap().push(message);
        Ok(())
    }
}

/// A target in a scratch dir: worktree, shim on disk, hook log and messages file.
struct ATarget {
    _dir: tempfile::TempDir,
    worktree: std::path::PathBuf,
    shim: std::path::PathBuf,
    hook_log: std::path::PathBuf,
    messages: std::path::PathBuf,
}

fn a_target() -> ATarget {
    let dir = tempfile::tempdir().expect("a scratch target");
    let worktree = dir.path().join("worktree");
    std::fs::create_dir_all(worktree.join(".tddy")).expect("the worktree .tddy dir");
    let hook_log = worktree.join(".tddy/hooks.log");
    let messages = std::path::PathBuf::from(tddy_core::remote_messages_file_in(&worktree));
    let shim = dir.path().join("tddy-tools");
    std::fs::write(
        &shim,
        tddy_host_roster::tddy_tools_shim(
            HOOK_TOKEN,
            &hook_log.to_string_lossy(),
            &messages.to_string_lossy(),
        ),
    )
    .expect("the shim is installed");
    ATarget {
        _dir: dir,
        worktree,
        shim,
        hook_log,
        messages,
    }
}

fn run_shim(target: &ATarget, args: &[&str]) -> (String, String) {
    let output = Command::new("bash")
        .arg(&target.shim)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("the shim runs");
    assert!(
        output.status.success(),
        "shim {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[tokio::test]
async fn a_shim_send_reaches_the_orchestrator_through_the_daemon_with_the_same_message_id() {
    // Given a target child with the shim installed
    let target = a_target();

    // When the child sends to its orchestrator with the shim
    let (stdout, _stderr) = run_shim(&target, &["send", "--to", ORCHESTRATOR, "tests are green"]);

    // And the daemon follows the hook log the shim appended to
    let answer: serde_json::Value =
        serde_json::from_str(stdout.trim()).expect("the send answer is JSON");
    let printed_id = answer["message_id"]
        .as_str()
        .expect("a message id")
        .to_string();
    let log = std::fs::read_to_string(&target.hook_log).expect("the hook log was appended");
    let line = log.lines().next().expect("one hook line");
    let parsed = HookLine::parse(line, HOOK_TOKEN).expect("the follower parses the line");
    let daemon = Arc::new(ARecordingDaemon::default());
    let sink = ActivityHookSink::new(
        Arc::clone(&daemon) as Arc<dyn HookReportDelivery>,
        CHILD,
        HOOK_TOKEN,
        "coder",
    );
    sink.deliver(parsed).await;

    // Then the orchestrator's inbox holds the text under the very id the child printed
    let posted = daemon.posted.lock().unwrap().clone();
    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].text, "tests are green");
    assert_eq!(posted[0].message_id, printed_id);
}

#[tokio::test]
async fn a_message_for_the_child_lands_in_the_file_its_monitor_prints() {
    // Given a target child whose hook log the daemon follows through a local shell
    // standing in for its target, and a daemon bus carrying the target-inbox
    // subscriber — the daemon's real delivery path for a posted message
    let target = a_target();
    let daemon = Arc::new(ARecordingDaemon::default());
    let sink = ActivityHookSink::new(
        Arc::clone(&daemon) as Arc<dyn HookReportDelivery>,
        CHILD,
        HOOK_TOKEN,
        "coder",
    );
    let shell: Arc<dyn tddy_remote_shell::RemoteShell> = Arc::new(LocalShell::new());
    let followers = tddy_agent_launch::remote_hook_follower::RemoteHookFollowers::new();
    let follower = tddy_agent_launch::remote_hook_follower::RemoteHookFollower::start(
        Arc::clone(&shell),
        &target.hook_log.to_string_lossy(),
        HOOK_TOKEN,
        Arc::new(sink),
    );
    followers.insert(CHILD, follower, shell, target.worktree.clone());
    let bus = tddy_session_activity::session_notifications::SessionNotificationBus::new()
        .with_subscriber(Arc::new(TargetInboxSubscriber::new(followers.clone())));

    // When the orchestrator's message is published on the daemon's bus, exactly as
    // PostSessionMessage publishes it
    bus.publish(tddy_session_activity::session_notifications::SessionNotification {
        session_id: ORCHESTRATOR.to_string(),
        os_user: "coder".to_string(),
        label: ORCHESTRATOR.to_string(),
        kind: tddy_session_activity::session_notifications::SessionNotificationKind::AttentionRequired,
        source: tddy_session_activity::session_notifications::SessionNotificationSource::Message,
        text: "rebase on main, please".to_string(),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: Some(tddy_daemon_kernel::session_notification::SessionMessage {
            to_session_id: CHILD.to_string(),
            message_id: "m-orch-1".to_string(),
            reply_to: None,
            text: "rebase on main, please".to_string(),
            to_daemon_instance_id: None,
        }),
        activity: None,
        at_unix_ms: 123,
        captured: None,
        passphrase: None,
    })
    .await;

    // Then the daemon has written it into the worktree file, and the child's
    // monitor prints it
    assert!(target.messages.exists(), "the messages file was written");
    let (stdout, _stderr) = run_shim(&target, &["monitor", "--once"]);
    assert!(stdout.contains("\"m-orch-1\""), "{stdout}");
    assert!(stdout.contains("rebase on main, please"), "{stdout}");
    followers.abort_hook_follower(CHILD);
}
