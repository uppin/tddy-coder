//! Integration tests: Presenter with broadcast event collection and StubBackend.
//!
//! Scenario-based tests that drive the full workflow without a terminal.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_coder::{ActivityEntry, AppMode, Presenter, UserIntent};
use tddy_core::{
    backend::{CodingBackend, InvokeRequest, InvokeResponse},
    output::SESSIONS_SUBDIR,
    post_workflow_github_pr_operator_elicitation_pending, read_changeset_on,
    should_reprompt_github_pr_on_resume, write_changeset_on,
    write_initial_tool_session_metadata_on, BackendError, ChangesetWorkflow,
    InitialToolSessionMetadataOpts, PresenterEvent, SharedBackend, StubBackend,
    WorkflowCompletePayload,
};
use tddy_workflow_recipes::{BugfixRecipe, TddRecipe};
use tokio::sync::broadcast;

/// Events collected from broadcast for assertions.
#[derive(Debug, Clone)]
pub enum TestEvent {
    ModeChanged(AppMode),
    ActivityLogged(ActivityEntry),
    GoalStarted(String),
    StateChanged { from: String, to: String },
    WorkflowComplete(Result<WorkflowCompletePayload, String>),
    AgentOutput(String),
    InboxChanged(Vec<String>),
}

fn presenter_event_to_test_event(ev: PresenterEvent) -> Option<TestEvent> {
    match ev {
        PresenterEvent::ModeChanged(details) => Some(TestEvent::ModeChanged(details.mode)),
        PresenterEvent::ActivityLogged(entry) => Some(TestEvent::ActivityLogged(entry)),
        PresenterEvent::GoalStarted(goal) => Some(TestEvent::GoalStarted(goal)),
        PresenterEvent::StateChanged { from, to } => Some(TestEvent::StateChanged { from, to }),
        PresenterEvent::WorkflowComplete(result) => Some(TestEvent::WorkflowComplete(result)),
        PresenterEvent::AgentOutput(text) => Some(TestEvent::AgentOutput(text)),
        PresenterEvent::InboxChanged(inbox) => Some(TestEvent::InboxChanged(inbox)),
        PresenterEvent::IntentReceived(_) => None,
        PresenterEvent::BackendSelected { .. } => None,
        PresenterEvent::ShouldQuit => None,
        PresenterEvent::AgentActivity(_) => None,
    }
}

/// Collects events from broadcast receiver. Call drain() during the loop to accumulate.
struct EventCollector {
    rx: broadcast::Receiver<PresenterEvent>,
    events: Vec<TestEvent>,
}

impl EventCollector {
    fn new(rx: broadcast::Receiver<PresenterEvent>) -> Self {
        Self {
            rx,
            events: Vec::new(),
        }
    }

    fn drain(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            if let Some(te) = presenter_event_to_test_event(ev) {
                self.events.push(te);
            }
        }
    }

    fn events(&self) -> &[TestEvent] {
        &self.events
    }
}

/// Creates a Presenter with broadcast and an EventCollector for assertions.
fn presenter_with_events(tddy_data_dir: PathBuf) -> (Presenter, EventCollector) {
    let (event_tx, event_rx) = broadcast::channel(256);
    let presenter = Presenter::new(
        "stub",
        "default",
        Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )),
        tddy_data_dir,
        tddy_fs_testing::disk_fs(),
    )
    .with_broadcast(event_tx);
    let collector = EventCollector::new(event_rx);
    (presenter, collector)
}

fn bugfix_presenter_with_events(tddy_data_dir: PathBuf) -> (Presenter, EventCollector) {
    let (event_tx, event_rx) = broadcast::channel(256);
    let presenter = Presenter::new(
        "stub",
        "default",
        Arc::new(BugfixRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )),
        tddy_data_dir,
        tddy_fs_testing::disk_fs(),
    )
    .with_broadcast(event_tx);
    let collector = EventCollector::new(event_rx);
    (presenter, collector)
}

fn fresh_tddy_home(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tddy-pi-{}-{}", label, uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("create fresh_tddy_home");
    dir
}

fn create_stub_backend() -> SharedBackend {
    SharedBackend::from_arc(Arc::new(StubBackend::new()))
}

/// Backend that fails plan invocations when working_dir is not a git repo.
/// Used to enforce that plan refinement uses repo_path (not session_dir.parent()) when session_dir is under sessions.
struct AssertingRepoBackend {
    inner: StubBackend,
}

impl AssertingRepoBackend {
    fn new() -> Self {
        Self {
            inner: StubBackend::new(),
        }
    }
}

#[async_trait]
impl CodingBackend for AssertingRepoBackend {
    fn submit_channel(&self) -> Option<&tddy_core::toolcall::SubmitResultChannel> {
        self.inner.submit_channel()
    }

    async fn invoke(&self, request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        if request.goal_id.as_str() == "plan" {
            if let Some(ref wd) = request.working_dir {
                let git_dir = wd.join(".git");
                if !git_dir.exists() {
                    return Err(BackendError::InvocationFailed(format!(
                        "plan working_dir must be a git repo (expected .git at {:?})",
                        git_dir
                    )));
                }
            }
        }
        self.inner.invoke(request).await
    }

    fn name(&self) -> &str {
        "asserting-repo"
    }
}

fn create_asserting_repo_backend() -> SharedBackend {
    SharedBackend::from_arc(Arc::new(AssertingRepoBackend::new()))
}

/// Full workflow scenario: SubmitFeatureInput → run to completion → assert WorkflowComplete(Ok).
#[test]
fn full_workflow_completes_with_stub_backend() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("full-wf"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-full");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );

    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::GoalStarted(g) if g == "plan")),
        "expected GoalStarted(plan) in events: {:?}",
        evs
    );
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_)))),
        "expected WorkflowComplete(Ok) in events: {:?}",
        evs
    );

    let activity_texts: Vec<&str> = evs
        .iter()
        .filter_map(|e| {
            if let TestEvent::ActivityLogged(entry) = e {
                Some(entry.text.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(
        activity_texts
            .iter()
            .any(|t| t.to_lowercase().contains("exited")),
        "expected activity log to contain an entry that the agent exited, got: {:?}",
        activity_texts
    );

    // Acceptance: success completion transitions to FeatureInput (not Done)
    assert!(
        matches!(presenter.state().mode, AppMode::FeatureInput),
        "after workflow completion, mode should be FeatureInput (ready for new workflow), got {:?}",
        presenter.state().mode
    );
}

/// Presenter/RPC-boundary guard: a View (browser PR-Stack chat) that connects to a live presenter
/// *after* the agent has produced output is replayed that output from the `connect_view` snapshot —
/// the source of truth the remote `TddyRemote.Stream` serves on open. This passes, proving the
/// RPC/presenter layer retains and would deliver the transcript; the reported "no agent response"
/// therefore originates at the web transport (the browser presenter stream never opens for a passive
/// viewer), not here.
#[test]
fn a_view_connecting_after_the_agent_produced_output_sees_it_in_the_snapshot() {
    use std::sync::mpsc;
    use tddy_core::ActivityKind;

    // Given — a presenter (stub backend) that ran a workflow to completion, producing agent output
    let (event_tx, _event_rx) = broadcast::channel(256);
    let (intent_tx, _intent_rx) = mpsc::channel();
    let mut presenter = Presenter::new(
        "stub",
        "default",
        Arc::new(TddRecipe::new(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )),
        fresh_tddy_home("view-snapshot"),
        tddy_fs_testing::disk_fs(),
    )
    .with_broadcast(event_tx)
    .with_intent_sender(intent_tx);
    let backend = create_stub_backend();
    let (output_dir, _guard) = common::temp_dir_with_git_repo("presenter-view-snapshot");
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );
    let mut iterations = 0;
    while !presenter.is_done() && iterations < 4000 {
        presenter.poll_workflow();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        presenter.is_done(),
        "workflow should complete; last mode: {:?}",
        presenter.state().mode
    );

    // When — a fresh View connects, as the web does when opening the session
    let conn = presenter
        .connect_view()
        .expect("connect_view requires broadcast + intent sender");

    // Then — the snapshot transcript the View is replayed with contains the agent's output
    let agent_output: Vec<String> = conn
        .state_snapshot
        .activity_log
        .iter()
        .filter(|e| matches!(e.kind, ActivityKind::AgentOutput))
        .map(|e| e.text.clone())
        .collect();
    assert!(
        !agent_output.is_empty(),
        "a View connecting after the agent produced output must find it in the connect_view \
         snapshot, but activity_log had no AgentOutput entries; kinds present: {:?}",
        conn.state_snapshot
            .activity_log
            .iter()
            .map(|e| format!("{:?}", e.kind))
            .collect::<Vec<_>>()
    );
}

/// Baseline: TDD recipe reaches `plan` after the user submits feature text with no initial prompt.
#[test]
fn tdd_workflow_starts_plan_after_feature_submit() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-tdd-feature-submit-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let (mut presenter, mut events) = presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-tdd-start");

    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));

    let mut iterations = 0;
    const MAX: usize = 4000;
    let mut saw_plan = false;
    while iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        for e in events.events() {
            if let TestEvent::WorkflowComplete(Err(msg)) = e {
                panic!("tdd workflow failed before plan: {}", msg);
            }
        }
        if events
            .events()
            .iter()
            .any(|e| matches!(e, TestEvent::GoalStarted(g) if g.as_str() == "plan"))
        {
            saw_plan = true;
            break;
        }
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        saw_plan,
        "expected GoalStarted(plan) within {} polls; last mode {:?}, events: {:?}",
        MAX,
        presenter.state().mode,
        events.events()
    );
}

/// Bugfix recipe: after the user submits feature text (same as pressing Enter in the TUI), the
/// workflow must emit [`GoalStarted`] for `reproduce` instead of failing during session bootstrap.
#[test]
fn bugfix_workflow_starts_reproduce_after_feature_submit() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-bugfix-feature-submit-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let (mut presenter, mut events) = bugfix_presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-bugfix-start");

    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput(
        "repro the crash".to_string(),
    ));

    let mut iterations = 0;
    const MAX: usize = 4000;
    let mut saw_reproduce = false;
    while iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        for e in events.events() {
            if let TestEvent::WorkflowComplete(Err(msg)) = e {
                panic!("bugfix workflow failed before reproduce goal: {}", msg);
            }
        }
        if events
            .events()
            .iter()
            .any(|e| matches!(e, TestEvent::GoalStarted(g) if g.as_str() == "reproduce"))
        {
            saw_reproduce = true;
            break;
        }
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        saw_reproduce,
        "expected GoalStarted(reproduce) within {} polls; last mode {:?}, events: {:?}",
        MAX,
        presenter.state().mode,
        events.events()
    );
}

/// Bugfix graph starts at **`interview`**: presenter must emit **`GoalStarted(interview)`** before **`reproduce`**.
#[test]
fn bugfix_workflow_emits_interview_before_reproduce() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-bugfix-interview-order-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let (mut presenter, mut events) = bugfix_presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-bugfix-interview-order");

    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput(
        "repro the crash".to_string(),
    ));

    let mut iterations = 0;
    const MAX: usize = 4000;
    let mut saw_reproduce = false;
    while iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        for e in events.events() {
            if let TestEvent::WorkflowComplete(Err(msg)) = e {
                panic!("bugfix workflow failed before reproduce goal: {}", msg);
            }
        }
        if events
            .events()
            .iter()
            .any(|e| matches!(e, TestEvent::GoalStarted(g) if g.as_str() == "reproduce"))
        {
            saw_reproduce = true;
            break;
        }
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        saw_reproduce,
        "expected GoalStarted(reproduce); last mode {:?}, events: {:?}",
        presenter.state().mode,
        events.events()
    );
    let ev = events.events();
    let first_interview = ev
        .iter()
        .position(|e| matches!(e, TestEvent::GoalStarted(g) if g.as_str() == "interview"));
    let first_reproduce = ev
        .iter()
        .position(|e| matches!(e, TestEvent::GoalStarted(g) if g.as_str() == "reproduce"));
    assert!(
        first_interview.is_some(),
        "expected GoalStarted(interview); events: {:?}",
        ev
    );
    assert!(
        first_reproduce.is_some(),
        "expected GoalStarted(reproduce); events: {:?}",
        ev
    );
    assert!(
        first_interview.unwrap() < first_reproduce.unwrap(),
        "interview must precede reproduce in emitted GoalStarted order; events: {:?}",
        ev
    );
}

/// feature: a preloaded `--prompt` lets the worker thread finish and drop `answer_rx` while
/// `workflow_result` is still unset. The next `SubmitFeatureInput` gets `SendError` on `answer_tx`
/// and is misrouted through `restart_workflow` (must reuse `workflow_session_dir` so no extra folder).
#[test]
fn bugfix_preloaded_then_first_typed_submit_without_poll_spawns_extra_session_dir() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-bugfix-preload-first-submit-race-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let fixed_sid = "019d38cf-b74f-7d40-93ae-dcc2bf3f6936";
    let session_path = sessions_base.join(SESSIONS_SUBDIR).join(fixed_sid);
    std::fs::create_dir_all(&session_path).expect("pre-created session dir");

    let (mut presenter, mut events) = bugfix_presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-bugfix-preload-race");

    presenter.start_workflow(
        backend,
        output_dir,
        Some(session_path.clone()),
        Some("preloaded SKIP_QUESTIONS".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !presenter.is_done(),
        "precondition: WorkflowComplete must not be processed yet (no poll_workflow)"
    );

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput(
        "user first typed feature SKIP_QUESTIONS".to_string(),
    ));

    let mut iterations = 0;
    const MAX: usize = 12000;
    while iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        if presenter.is_done() {
            break;
        }
        if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        presenter.is_done(),
        "expected workflow to settle; mode {:?}, iterations {}",
        presenter.state().mode,
        iterations
    );

    // Then
    let sessions_subdir = sessions_base.join(SESSIONS_SUBDIR);
    let dir_count = std::fs::read_dir(&sessions_subdir)
        .expect("read sessions subdir")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .count();

    assert_eq!(
        dir_count, 1,
        "only the bound session directory may exist under sessions/; extra directories indicate \
         the first typed submit was misrouted after a fast preloaded run (disconnected answer_tx). \
         count={}",
        dir_count
    );
    let _ = std::fs::remove_dir_all(&sessions_base);
}

/// After a bugfix run completes, the user often submits another feature from the same web or CLI
/// session folder. `restart_workflow` must pass that session directory into `run_workflow` so the
/// second run does not silently allocate a new UUID directory under tddy_data_dir (which makes
/// the original path look abandoned and resembles a failed start).
#[test]
fn bugfix_second_run_reuses_presenter_session_dir_after_workflow_complete() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-bugfix-reuse-fixed-session-dir-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let fixed_sid = "019d38cf-b74f-7d40-93ae-dcc2bf3f6936";
    let session_path = sessions_base.join(SESSIONS_SUBDIR).join(fixed_sid);
    std::fs::create_dir_all(&session_path).expect("pre-created session dir");

    let (mut presenter, mut events) = bugfix_presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-bugfix-reuse");

    presenter.start_workflow(
        backend.clone(),
        output_dir,
        Some(session_path.clone()),
        Some("first run SKIP_QUESTIONS".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    const MAX: usize = 8000;
    while !presenter.is_done() && iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        presenter.is_done(),
        "first bugfix run should complete; mode {:?}",
        presenter.state().mode
    );
    events.drain();
    let first_ok_count = events
        .events()
        .iter()
        .filter(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_))))
        .count();
    assert_eq!(first_ok_count, 1, "expected one WorkflowComplete(Ok)");

    // When (second run)
    presenter.handle_intent(UserIntent::SubmitFeatureInput(
        "second run SKIP_QUESTIONS".to_string(),
    ));

    iterations = 0;
    while !presenter.is_done() && iterations < MAX {
        presenter.poll_workflow();
        events.drain();
        for e in events.events() {
            if let TestEvent::WorkflowComplete(Err(msg)) = e {
                panic!("second bugfix workflow failed: {}", msg);
            }
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        presenter.is_done(),
        "second bugfix run should complete; mode {:?}",
        presenter.state().mode
    );

    // Then
    events.drain();
    let last_session_dir: Option<PathBuf> = events.events().iter().rev().find_map(|e| {
        if let TestEvent::WorkflowComplete(Ok(p)) = e {
            p.session_dir.clone()
        } else {
            None
        }
    });

    assert_eq!(
        last_session_dir,
        Some(session_path.clone()),
        "second workflow must reuse the same session_dir as the first run; got {:?}. \
         Otherwise the folder the user opened (daemon/web session path) never receives the new run.",
        last_session_dir
    );
}

/// Acceptance: SubmitFeatureInput after completion spawns new workflow.
/// Workflow completes -> FeatureInput -> user submits new feature -> new workflow runs to completion.
#[test]
fn submit_feature_input_after_completion_restarts_workflow() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("restart-wf"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-restart");

    // When (first workflow)
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend.clone(),
        output_dir.clone(),
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then (first)
    assert!(
        presenter.is_done(),
        "first workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    assert!(
        matches!(presenter.state().mode, AppMode::FeatureInput),
        "after first completion, mode should be FeatureInput"
    );

    events.drain();
    let first_complete_count = events
        .events()
        .iter()
        .filter(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_))))
        .count();
    assert_eq!(
        first_complete_count, 1,
        "expected exactly one WorkflowComplete(Ok) so far"
    );

    // When (second workflow)
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth 2".to_string()));

    iterations = 0;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then (second)
    assert!(
        presenter.is_done(),
        "second workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );

    events.drain();
    let total_complete_count = events
        .events()
        .iter()
        .filter(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_))))
        .count();
    assert_eq!(
        total_complete_count, 2,
        "expected two WorkflowComplete(Ok) events (one per workflow)"
    );
}

/// When output_dir is "." (TUI default), session_dir must be under tddy_data_dir_path (~/.tddy/sessions),
/// not under the resolved current_dir. MDs (PRD.md, progress.md, etc.) go to session_dir.
#[test]
fn session_dir_under_sessions_base_when_output_dir_is_dot() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-session-dir-test-sessions-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("create sessions base");
    let sessions_base_str = sessions_base.to_str().expect("path");

    let (repo_dir, _) = common::temp_dir_with_git_repo("session-dir-test");

    let (mut presenter, mut events) = presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();

    let original_cwd = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&repo_dir).expect("chdir to repo");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Auth feature".to_string()));
    presenter.start_workflow(
        backend,
        std::path::PathBuf::from("."),
        None,
        Some("Auth feature".to_string()),
        None,
        None,
        false,
        Some(uuid::Uuid::now_v7().to_string()),
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    let _ = std::env::set_current_dir(&original_cwd);

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );

    events.drain();
    let payload = events
        .events()
        .iter()
        .find_map(|e| match e {
            TestEvent::WorkflowComplete(Ok(p)) => Some(p.clone()),
            _ => None,
        })
        .expect("WorkflowComplete(Ok) with payload");

    let session_dir = payload
        .session_dir
        .as_ref()
        .expect("session_dir must be set in payload");

    let expected_sessions_base = Path::new(sessions_base_str);
    let expected_plan_parent = expected_sessions_base.join(SESSIONS_SUBDIR);
    assert!(
        session_dir.starts_with(&expected_plan_parent),
        "session_dir {:?} must be under {}/sessions/ (tddy_data_dir_path), not under repo {:?}",
        session_dir,
        sessions_base_str,
        repo_dir
    );
    assert!(
        !session_dir.starts_with(&repo_dir),
        "session_dir {:?} must NOT be under repo {:?}",
        session_dir,
        repo_dir
    );

    let _ = std::fs::remove_dir_all(&sessions_base);
    let _ = std::fs::remove_dir_all(repo_dir.parent().unwrap_or(&repo_dir));
}

/// When session_dir is under sessions (output_dir "."), RefinePlan must use repo_path from changeset
/// for output_dir, not session_dir.parent(). AssertingRepoBackend fails if plan working_dir lacks .git.
#[test]
fn session_dir_under_sessions_refine_uses_repo_as_working_dir() {
    // Given
    let sessions_base =
        std::env::temp_dir().join(format!("tddy-plan-refine-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("create sessions base");

    let (repo_dir, _) = common::temp_dir_with_git_repo("plan-refine-repo");

    let (mut presenter, mut events) = presenter_with_events(sessions_base.clone());
    let backend = create_asserting_repo_backend();

    let original_cwd = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&repo_dir).expect("chdir to repo");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Auth feature".to_string()));
    presenter.start_workflow(
        backend,
        std::path::PathBuf::from("."),
        None,
        Some("Auth feature".to_string()),
        None,
        None,
        false,
        Some(uuid::Uuid::now_v7().to_string()),
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut plan_review_count = 0;
    let mut saw_error_recovery = false;
    while !presenter.is_done() && !saw_error_recovery && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            plan_review_count += 1;
            if plan_review_count == 1 {
                presenter.handle_intent(UserIntent::RefineSessionDocument);
            } else {
                presenter.handle_intent(UserIntent::ApproveSessionDocument);
            }
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if (matches!(presenter.state().mode, AppMode::MarkdownViewer { .. })
            && presenter.state().plan_refinement_pending)
            || matches!(presenter.state().mode, AppMode::TextInput { .. })
        {
            presenter.handle_intent(UserIntent::AnswerText(
                "Add OAuth support to the plan".to_string(),
            ));
        } else if matches!(presenter.state().mode, AppMode::ErrorRecovery { .. }) {
            saw_error_recovery = true;
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    let _ = std::env::set_current_dir(&original_cwd);
    let _ = std::fs::remove_dir_all(&sessions_base);
    let _ = std::fs::remove_dir_all(repo_dir.parent().unwrap_or(&repo_dir));

    // Then
    assert!(
        !saw_error_recovery,
        "refine must use repo_path for output_dir when session_dir is under sessions; got ErrorRecovery: {:?}",
        presenter.state().mode
    );
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    assert!(
        plan_review_count >= 2,
        "expected DocumentReview at least twice (initial + after refine)"
    );
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_)))),
        "expected WorkflowComplete(Ok); refine must use repo_path for output_dir when session_dir is under sessions. Events: {:?}",
        evs
    );
}

/// Clarification scenario: StubBackend with CLARIFY → AnswerSelect → assert answers sent.
#[test]
fn clarification_roundtrip_sends_answers() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("clarify"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-clarify");

    // When
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("CLARIFY test".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter().any(
            |e| matches!(e, TestEvent::ModeChanged(AppMode::Select { .. }))
                || matches!(e, TestEvent::ModeChanged(AppMode::DocumentReview { .. }))
        ),
        "expected Select mode during clarification: {:?}",
        evs
    );
    let result = presenter
        .take_workflow_result()
        .expect("should have result");
    assert!(
        result.is_ok(),
        "expected workflow to complete successfully, got: {:?}",
        result
    );
}

/// Inbox scenario: QueuePrompt during Running → WorkflowComplete → assert dequeued.
#[test]
fn inbox_queue_and_dequeue() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("inbox"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-inbox");

    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    // When
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 1500;
    let mut queued = false;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        // Handle intents; approve sets Running, so we can queue in same iteration.
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        }
        if matches!(presenter.state().mode, AppMode::Running) && !queued {
            presenter.handle_intent(UserIntent::QueuePrompt("fix the login bug".to_string()));
            queued = true;
        }
        if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::InboxChanged(inbox) if inbox.len() == 1)),
        "expected InboxChanged with 1 item: {:?}",
        evs
    );
}

/// Plan approval: After plan completes, DocumentReview mode appears. ApprovePlan proceeds to next step.
#[test]
fn plan_approval_approve_proceeds_to_next_step() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("plan-approve"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-plan-approve");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::ModeChanged(AppMode::DocumentReview { .. }))),
        "expected DocumentReview mode: {:?}",
        evs
    );
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_)))),
        "expected WorkflowComplete(Ok): {:?}",
        evs
    );
}

/// Plan approval: ViewPlan opens MarkdownViewer, DismissViewer returns to DocumentReview, ApprovePlan proceeds.
#[test]
fn plan_approval_view_then_approve() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("plan-view"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-plan-view");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut viewed = false;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::MarkdownViewer { .. }) {
            if !viewed {
                presenter.handle_intent(UserIntent::DismissViewer);
                viewed = true;
            }
        } else if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            if viewed {
                presenter.handle_intent(UserIntent::ApproveSessionDocument);
            } else {
                presenter.handle_intent(UserIntent::ViewSessionDocument);
            }
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::ModeChanged(AppMode::MarkdownViewer { .. }))),
        "expected MarkdownViewer mode: {:?}",
        evs
    );
}

/// PRD (activity pane): Refine from the markdown plan view must not replace the PRD with a
/// full-screen TextInput — refinement is entered via the prompt bar while PRD stays visible.
#[test]
fn plan_view_refinement_submits_without_dismissing_markdown() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("plan-refine-notext"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-refine-without-textinput");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut triggered_refine = false;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ViewSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::MarkdownViewer { .. })
            && !triggered_refine
        {
            presenter.handle_intent(UserIntent::RefineSessionDocument);
            triggered_refine = true;
            assert!(
                !matches!(presenter.state().mode, AppMode::TextInput { .. }),
                "RefineSessionDocument with PRD visible must not switch to TextInput; got {:?}",
                presenter.state().mode
            );
            // The presenter now waits for feedback typed in the prompt bar, so the workflow
            // cannot finish on its own: there is nothing further to drive.
            break;
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("fallback".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        triggered_refine,
        "expected to reach MarkdownViewer and issue RefineSessionDocument; last mode: {:?}",
        presenter.state().mode
    );
    assert!(
        matches!(presenter.state().mode, AppMode::MarkdownViewer { .. }),
        "the PRD must stay visible while refinement is entered via the prompt bar; got {:?}",
        presenter.state().mode
    );
}

/// Plan approval: RefinePlan opens MarkdownViewer + prompt refinement; AnswerText sends feedback; plan re-runs, approval re-appears.
#[test]
fn plan_approval_refine_re_shows_approval() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("plan-refine"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-plan-refine");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut plan_review_count = 0;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            plan_review_count += 1;
            if plan_review_count == 1 {
                presenter.handle_intent(UserIntent::RefineSessionDocument);
            } else {
                presenter.handle_intent(UserIntent::ApproveSessionDocument);
            }
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if (matches!(presenter.state().mode, AppMode::MarkdownViewer { .. })
            && presenter.state().plan_refinement_pending)
            || matches!(presenter.state().mode, AppMode::TextInput { .. })
        {
            presenter.handle_intent(UserIntent::AnswerText(
                "Add OAuth support to the plan".to_string(),
            ));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );
    assert!(
        plan_review_count >= 2,
        "expected DocumentReview at least twice (initial + after refine)"
    );
}

/// Plan approval from viewer: ViewPlan → ApprovePlan directly in MarkdownViewer (no DismissViewer) → workflow completes.
/// Asserts presenter is_done() and DocumentReview appears exactly once (no return to DocumentReview after viewer approval).
#[test]
fn plan_approval_from_markdown_viewer() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("viewer-approve"));
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-viewer-approve");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("Build auth".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    let mut approved_from_viewer = false;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) && !approved_from_viewer
        {
            presenter.handle_intent(UserIntent::ViewSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::MarkdownViewer { .. })
            && !approved_from_viewer
        {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
            approved_from_viewer = true;
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete after approving from viewer; last mode: {:?}",
        presenter.state().mode
    );

    events.drain();
    let evs = events.events();
    let plan_review_count = evs
        .iter()
        .filter(|e| matches!(e, TestEvent::ModeChanged(AppMode::DocumentReview { .. })))
        .count();
    assert_eq!(
        plan_review_count, 1,
        "DocumentReview should appear exactly once when approving directly from viewer: {:?}",
        evs
    );
}

/// Error scenario: StubBackend with FAIL_INVOKE → assert WorkflowComplete(Err).
#[test]
fn workflow_error_propagates() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("error-propagate"));
    let backend = create_stub_backend();
    let output_dir = std::env::temp_dir().join("tddy-presenter-test-error");

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput(
        "FAIL_INVOKE test".to_string(),
    ));
    presenter.start_workflow(
        backend,
        output_dir,
        None,
        Some("FAIL_INVOKE test".to_string()),
        None,
        None,
        false,
        None,
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 200;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    events.drain();
    let evs = events.events();
    assert!(
        evs.iter()
            .any(|e| matches!(e, TestEvent::WorkflowComplete(Err(_)))),
        "expected WorkflowComplete(Err) for FAIL_INVOKE: {:?}",
        evs
    );

    let activity_texts: Vec<&str> = evs
        .iter()
        .filter_map(|e| {
            if let TestEvent::ActivityLogged(entry) = e {
                Some(entry.text.as_str())
            } else {
                None
            }
        })
        .collect();
    assert!(
        activity_texts
            .iter()
            .any(|t| t.to_lowercase().contains("fail") || t.to_lowercase().contains("error")),
        "expected activity log to contain an entry indicating the workflow failure, got: {:?}",
        activity_texts
    );
}

#[test]
fn github_pr_post_workflow_elicitation_precedes_workflow_complete_when_opted_in() {
    // Given
    let session_dir = common::isolated_presenter_session_dir("presenter-post-wf-pr");
    let session_id = session_dir
        .file_name()
        .and_then(|n| n.to_str())
        .expect("session id from dir basename")
        .to_string();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-post-wf-pr-repo");
    common::write_changeset_for_session(&session_dir, &session_id, &output_dir);

    let mut cs =
        read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).expect("read seeded changeset");
    cs.workflow = Some(ChangesetWorkflow {
        post_workflow_open_github_pr: Some(true),
        post_workflow_remove_session_worktree: Some(false),
        ..Default::default()
    });
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs)
        .expect("write changeset with post-workflow workflow");

    std::fs::write(
        session_dir.join("PRD.md"),
        "# PRD\n\n## Summary\nMinimal PRD for presenter post-workflow integration test.\n",
    )
    .expect("write PRD.md for resume-from-Planned session");

    write_initial_tool_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        InitialToolSessionMetadataOpts {
            project_id: "test-proj".to_string(),
            repo_path: Some(
                output_dir
                    .canonicalize()
                    .unwrap_or(output_dir.clone())
                    .display()
                    .to_string(),
            ),
            ..Default::default()
        },
    )
    .expect("write session metadata");

    assert!(
        post_workflow_github_pr_operator_elicitation_pending(cs.workflow.as_ref()),
        "seeded changeset must request the post-workflow GitHub PR operator prompt"
    );

    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("post-wf-pr"));
    let backend = create_stub_backend();

    // When
    presenter.handle_intent(UserIntent::SubmitFeatureInput("Build auth".to_string()));
    presenter.start_workflow(
        backend,
        output_dir,
        Some(session_dir.clone()),
        Some("Build auth".to_string()),
        None,
        None,
        false,
        Some(session_id.clone()),
        None,
        None,
    );

    let mut iterations = 0;
    let max_iterations = 4000;
    while !presenter.is_done() && iterations < max_iterations {
        presenter.poll_workflow();
        events.drain();
        if matches!(presenter.state().mode, AppMode::DocumentReview { .. }) {
            presenter.handle_intent(UserIntent::ApproveSessionDocument);
        } else if matches!(presenter.state().mode, AppMode::Select { .. }) {
            presenter.handle_intent(UserIntent::AnswerSelect(0));
        } else if matches!(presenter.state().mode, AppMode::MultiSelect { .. }) {
            presenter.handle_intent(UserIntent::AnswerMultiSelect(vec![0], None));
        } else if matches!(presenter.state().mode, AppMode::TextInput { .. }) {
            presenter.handle_intent(UserIntent::AnswerText("test".to_string()));
        }
        iterations += 1;
        std::thread::sleep(Duration::from_millis(10));
    }

    // Then
    assert!(
        presenter.is_done(),
        "workflow should complete within {} iterations; last mode: {:?}",
        max_iterations,
        presenter.state().mode
    );

    events.drain();
    let evs: Vec<TestEvent> = events.events().to_vec();

    let payload = evs
        .iter()
        .find_map(|e| {
            if let TestEvent::WorkflowComplete(Ok(p)) = e {
                Some(p.clone())
            } else {
                None
            }
        })
        .expect("WorkflowComplete(Ok) payload");

    let out_session_dir = payload
        .session_dir
        .as_ref()
        .expect("WorkflowComplete must carry session_dir");

    assert_eq!(
        out_session_dir, &session_dir,
        "workflow must complete in the pre-seeded session directory"
    );

    let persisted_pr_phase = read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read_changeset after workflow")
        .workflow
        .as_ref()
        .and_then(|w| w.github_pr_status.as_ref().map(|s| s.phase.clone()));

    assert!(
        should_reprompt_github_pr_on_resume(persisted_pr_phase.as_deref()),
        "expected non-terminal github_pr_status.phase after operator consented to PR automation; got persisted_pr_phase={persisted_pr_phase:?}"
    );

    let wc_idx = evs
        .iter()
        .position(|e| matches!(e, TestEvent::WorkflowComplete(Ok(_))))
        .expect("WorkflowComplete(Ok) index");

    let has_post_workflow_github_select = evs[..wc_idx].iter().any(|e| {
        if let TestEvent::ModeChanged(AppMode::Select { question, .. }) = e {
            let blob = format!("{} {}", question.header, question.question);
            blob.to_ascii_lowercase().contains("github")
        } else {
            false
        }
    });

    assert!(
        has_post_workflow_github_select,
        "expected a presenter Select gate mentioning GitHub before WorkflowComplete(Ok); events: {:?}",
        evs
    );
}

// --- Activity prompts in log / streaming PRD (queued prefix is the stable acceptance contract) ---

/// Queued inbox prompts must appear as activity lines with this prefix (PRD).
const QUEUED_PROMPT_ACTIVITY_PREFIX: &str = "Queued: ";

#[test]
fn submit_feature_input_appends_user_prompt_activity() {
    // Given
    let sessions_base = std::env::temp_dir().join(format!(
        "tddy-presenter-user-prompt-activity-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&sessions_base);
    std::fs::create_dir_all(&sessions_base).expect("sessions base");

    let (mut presenter, mut events) = presenter_with_events(sessions_base.clone());
    let backend = create_stub_backend();
    let (output_dir, _) = common::temp_dir_with_git_repo("presenter-user-prompt-activity");

    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );

    // When
    let prompt = "Build auth for acceptance test";
    presenter.handle_intent(UserIntent::SubmitFeatureInput(prompt.to_string()));
    events.drain();

    // Then
    assert!(
        presenter
            .state()
            .activity_log
            .iter()
            .any(|e| e.text == prompt),
        "expected activity log to record submitted feature prompt text (PRD); got {:?}",
        presenter.state().activity_log
    );

    let logged = events.events().iter().any(|e| {
        if let TestEvent::ActivityLogged(entry) = e {
            entry.text == prompt
        } else {
            false
        }
    });
    assert!(
        logged,
        "expected ActivityLogged broadcast for user prompt (remote sessions); events: {:?}",
        events.events()
    );
}

#[test]
fn queue_prompt_appends_queued_prompt_activity() {
    // Given
    let (mut presenter, mut events) = presenter_with_events(fresh_tddy_home("queue-prompt"));
    let text = "follow-up prompt for activity log";

    // When
    presenter.handle_intent(UserIntent::QueuePrompt(text.to_string()));
    events.drain();

    // Then

    assert!(
        presenter.state().activity_log.iter().any(|e| {
            e.text.starts_with(QUEUED_PROMPT_ACTIVITY_PREFIX) && e.text.contains(text)
        }),
        "expected activity log to record queued prompt with prefix {:?} (PRD); got {:?}",
        QUEUED_PROMPT_ACTIVITY_PREFIX,
        presenter.state().activity_log
    );

    let logged = events.events().iter().any(|e| {
        if let TestEvent::ActivityLogged(entry) = e {
            entry.text.starts_with(QUEUED_PROMPT_ACTIVITY_PREFIX) && entry.text.contains(text)
        } else {
            false
        }
    });
    assert!(
        logged,
        "expected ActivityLogged broadcast for queued prompt; events: {:?}",
        events.events()
    );
}
