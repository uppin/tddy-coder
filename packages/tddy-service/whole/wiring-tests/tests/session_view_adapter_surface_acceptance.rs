//! Session RPC-surface acceptance: a per-session process assembles the set of RPC services it
//! exposes to remote UIs (browser View adapter, etc.). The architecture is UI → View-adapter RPC →
//! Presenter (actions in, events out), and LiveKit is *just an RPC protocol* carrying that surface.
//! So whatever transport a session serves, the assembled surface MUST route the Presenter's
//! `TddyRemote` View-adapter — otherwise a remote View can neither see agent responses nor send
//! prompts. These tests pin that invariant on `session_view_adapter_surface`, the single place that
//! mounts the Presenter onto a session's RPC surface.

mod support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use prost::Message;
use tokio::sync::broadcast;
use tokio::sync::mpsc as tokio_mpsc;

use tddy_agent_backend::stub_shared_backend;
use tddy_presenter::{Presenter, PresenterEvent, ViewConnection};
use tddy_rpc::{MultiRpcService, RequestMetadata, ResponseBody, RpcBridge, RpcMessage};
use tddy_service::session_view_adapter_surface;
use tddy_service_interface::gen::{
    client_message, server_message, ClientMessage, ServerMessage, SubmitFeatureInput,
};
use tddy_workflow_recipes::TddRecipe;

use support::a_workflow_host;

type ViewFactory = Arc<dyn Fn() -> Option<ViewConnection> + Send + Sync>;

/// A real Presenter (StubBackend + TddRecipe) polling intents and the workflow in a background
/// thread — the source of truth a remote View adapter connects to. Returns a clone of the
/// Presenter's event broadcast sender (so a test can emit a live event), the `connect_view`
/// factory a session wires its RPC surface to, and a guard that stops the poll loop when dropped.
fn a_running_presenter() -> (
    broadcast::Sender<PresenterEvent>,
    ViewFactory,
    PresenterPollGuard,
) {
    let (event_tx, _) = broadcast::channel(256);
    let event_tx_for_test = event_tx.clone();
    let (intent_tx, intent_rx) = mpsc::channel();

    let tddy_data_dir = std::env::temp_dir().join(format!(
        "tddy-service-surface-home-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&tddy_data_dir).unwrap();
    let mut presenter = Presenter::new(
        "stub",
        "opus",
        Arc::new(TddRecipe::new(
            tddy_session_worktree::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs(),
            ),
            tddy_fs_testing::disk_fs(),
        )),
        tddy_data_dir,
        a_workflow_host(),
    )
    .with_broadcast(event_tx)
    .with_intent_sender(intent_tx);
    let backend = stub_shared_backend();
    let output_dir = std::env::temp_dir().join("tddy-service-surface-out");
    std::fs::create_dir_all(&output_dir).unwrap();
    presenter.start_workflow(
        backend, output_dir, None, None, None, None, false, None, None, None,
    );
    let presenter = Arc::new(Mutex::new(presenter));

    let shutdown = Arc::new(AtomicBool::new(false));
    let join = thread::spawn({
        let shutdown = shutdown.clone();
        let presenter = presenter.clone();
        move || {
            for _ in 0..500 {
                if shutdown.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(mut p) = presenter.lock() {
                    while let Ok(intent) = intent_rx.try_recv() {
                        p.handle_intent(intent);
                    }
                    p.poll_workflow();
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    });

    let view_factory: ViewFactory = {
        let presenter = presenter.clone();
        Arc::new(move || presenter.lock().ok().and_then(|p| p.connect_view()))
    };

    (
        event_tx_for_test,
        view_factory,
        PresenterPollGuard {
            shutdown,
            join: Some(join),
        },
    )
}

/// Stops the presenter poll loop when the test ends.
struct PresenterPollGuard {
    shutdown: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}

impl Drop for PresenterPollGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Drive a `SubmitFeatureInput` action into `surface` exactly as a LiveKit-connected browser
/// View would — over the `tddy.v1.TddyRemote/Stream` bidi RPC dispatched by the surface's
/// `MultiRpcService` — and collect the Presenter events streamed back, until both `GoalStarted`
/// and `ModeChanged` arrive or a short deadline passes.
async fn presenter_events_after_submit(
    surface: MultiRpcService,
    feature: &str,
) -> Vec<server_message::Event> {
    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    tx.send(RpcMessage {
        payload: ClientMessage {
            intent: Some(client_message::Intent::SubmitFeatureInput(
                SubmitFeatureInput {
                    text: feature.to_string(),
                },
            )),
        }
        .encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    })
    .await
    .unwrap();
    drop(tx);

    let handle = RpcBridge::new(surface)
        .start_bidi_stream(
            "tddy.v1.TddyRemote",
            "Stream",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("session surface must route tddy.v1.TddyRemote/Stream to the Presenter");

    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected a streaming response body"),
    };

    let mut events = Vec::new();
    for _ in 0..50 {
        if let Ok(Some(Ok(bytes))) =
            tokio::time::timeout(Duration::from_millis(200), output_rx.recv()).await
        {
            let msg = ServerMessage::decode(&bytes[..]).expect("decode ServerMessage");
            if let Some(event) = msg.event {
                events.push(event);
                let has_goal = events
                    .iter()
                    .any(|e| matches!(e, server_message::Event::GoalStarted(_)));
                let has_mode = events
                    .iter()
                    .any(|e| matches!(e, server_message::Event::ModeChanged(_)));
                if has_goal && has_mode {
                    break;
                }
            }
        }
    }
    events
}

#[tokio::test]
async fn session_surface_streams_presenter_events_to_a_remote_view() {
    // Given — a running Presenter and the RPC surface a per-session process serves to remote
    // Views (here only the Presenter View-adapter itself needs to be present)
    let (_event_tx, view_factory, _presenter) = a_running_presenter();
    let surface = session_view_adapter_surface(vec![], view_factory);

    // When — a remote View submits a feature-request action over the surface
    let events = presenter_events_after_submit(surface, "test feature").await;

    // Then — the Presenter's events stream back out to the View through the surface
    let has_goal_started = events
        .iter()
        .any(|e| matches!(e, server_message::Event::GoalStarted(_)));
    let has_mode_changed = events
        .iter()
        .any(|e| matches!(e, server_message::Event::ModeChanged(_)));
    assert!(
        has_goal_started,
        "expected GoalStarted to reach the View through the session surface, got: {:?}",
        events
    );
    assert!(
        has_mode_changed,
        "expected ModeChanged to reach the View through the session surface, got: {:?}",
        events
    );
}

/// The ACP mirror rides the *same* session surface as `TddyRemote` (the user's requirement:
/// "the ACP mirror should be done via the LiveKit session connection"). This pins that a real
/// `tddy.acp.v1.AcpService/Session` bidi call, dispatched by the surface's `MultiRpcService`,
/// (a) completes the `initialize` handshake with a correlated `InitializeResponse`, and (b)
/// forwards a live Presenter `AgentOutput` back as an ACP `AgentMessageChunk` session update —
/// i.e. a browser can drive this session over ACP and see the agent talk.
#[tokio::test]
async fn acp_session_handshakes_then_streams_agent_output_as_a_session_update() {
    use tddy_service_acp::proto::{
        acp_agent_message, acp_client_message, content_block, session_update, AcpAgentMessage,
        AcpClientMessage, InitializeRequest,
    };

    // Given — the session surface (Presenter + mounted TddyRemote + AcpService)
    let (event_tx, view_factory, _presenter) = a_running_presenter();
    let surface = session_view_adapter_surface(vec![], view_factory);

    // When — an ACP client opens Session and sends `initialize` (id = 1)
    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    tx.send(RpcMessage {
        payload: AcpClientMessage {
            id: 1,
            msg: Some(acp_client_message::Msg::Initialize(
                InitializeRequest::default(),
            )),
        }
        .encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    })
    .await
    .unwrap();

    let handle = RpcBridge::new(surface)
        .start_bidi_stream(
            "tddy.acp.v1.AcpService",
            "Session",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("session surface must route tddy.acp.v1.AcpService/Session");
    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected a streaming response body"),
    };

    // Then (a) — the handshake replies with a correlated InitializeResponse
    let init = match tokio::time::timeout(Duration::from_millis(300), output_rx.recv()).await {
        Ok(Some(Ok(bytes))) => AcpAgentMessage::decode(&bytes[..]).expect("decode"),
        other => panic!("expected an InitializeResponse frame, got {other:?}"),
    };
    assert_eq!(init.id, 1, "InitializeResponse must echo the request id");
    assert!(
        matches!(init.msg, Some(acp_agent_message::Msg::Initialize(_))),
        "first reply must be InitializeResponse, got {:?}",
        init.msg
    );

    // When — a live agent output is broadcast to the connected view
    event_tx
        .send(PresenterEvent::AgentOutput("hello from the agent".into()))
        .expect("broadcast agent output");

    // Then (b) — it arrives as an ACP AgentMessageChunk carrying the text
    let mut got_text = None;
    for _ in 0..20 {
        let m = match tokio::time::timeout(Duration::from_millis(300), output_rx.recv()).await {
            Ok(Some(Ok(bytes))) => AcpAgentMessage::decode(&bytes[..]).expect("decode"),
            _ => break,
        };
        if let Some(acp_agent_message::Msg::SessionUpdate(notif)) = m.msg {
            if let Some(session_update::Update::AgentMessageChunk(chunk)) =
                notif.update.and_then(|u| u.update)
            {
                if let Some(content_block::Block::Text(t)) = chunk.content.and_then(|c| c.block) {
                    got_text = Some(t.text);
                    break;
                }
            }
        }
    }
    assert_eq!(
        got_text.as_deref(),
        Some("hello from the agent"),
        "live AgentOutput must reach the ACP client as an AgentMessageChunk"
    );
}

/// A blocked clarification must round-trip over ACP: when the Presenter enters `AppMode::Select`,
/// the ACP client receives an agent-initiated `request_permission` carrying one option per choice
/// (plus an "Other" affordance when allowed). This pins the outbound half of the permission
/// round-trip; the inbound reply→`AnswerSelect` half is unit-tested in `convert_acp`.
#[tokio::test]
async fn acp_session_maps_a_select_clarification_to_a_request_permission() {
    use tddy_presenter::{AppMode, ModeChangedDetails};
    use tddy_service_acp::proto::{
        acp_agent_message, acp_client_message, AcpAgentMessage, AcpClientMessage, InitializeRequest,
    };
    use tddy_workflow::{ClarificationQuestion, QuestionOption};

    // Given — the session surface with a connected ACP client
    let (event_tx, view_factory, _presenter) = a_running_presenter();
    let surface = session_view_adapter_surface(vec![], view_factory);

    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    tx.send(RpcMessage {
        payload: AcpClientMessage {
            id: 1,
            msg: Some(acp_client_message::Msg::Initialize(
                InitializeRequest::default(),
            )),
        }
        .encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    })
    .await
    .unwrap();

    let handle = RpcBridge::new(surface)
        .start_bidi_stream(
            "tddy.acp.v1.AcpService",
            "Session",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("route AcpService/Session");
    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected streaming"),
    };

    // Drain the InitializeResponse so the view is subscribed before we broadcast.
    match tokio::time::timeout(Duration::from_millis(300), output_rx.recv()).await {
        Ok(Some(Ok(bytes))) => {
            let m = AcpAgentMessage::decode(&bytes[..]).expect("decode");
            assert!(matches!(m.msg, Some(acp_agent_message::Msg::Initialize(_))));
        }
        other => panic!("expected InitializeResponse, got {other:?}"),
    }

    // When — the Presenter blocks on a single-select clarification
    event_tx
        .send(PresenterEvent::ModeChanged(ModeChangedDetails {
            mode: AppMode::Select {
                question: ClarificationQuestion {
                    header: "Backend".into(),
                    question: "Which backend?".into(),
                    options: vec![
                        QuestionOption {
                            label: "Claude".into(),
                            description: String::new(),
                        },
                        QuestionOption {
                            label: "Cursor".into(),
                            description: String::new(),
                        },
                    ],
                    multi_select: false,
                    allow_other: false,
                },
                question_index: 0,
                total_questions: 1,
                initial_selected: 0,
            },
            plan_refinement_pending: false,
            skills_project_root: None,
            awaiting_open_answer: false,
        }))
        .expect("broadcast ModeChanged(Select)");

    // Then — a request_permission arrives with one option per choice
    let mut options = None;
    for _ in 0..20 {
        let m = match tokio::time::timeout(Duration::from_millis(300), output_rx.recv()).await {
            Ok(Some(Ok(bytes))) => AcpAgentMessage::decode(&bytes[..]).expect("decode"),
            _ => break,
        };
        if let Some(acp_agent_message::Msg::RequestPermission(req)) = m.msg {
            options = Some(req.options);
            break;
        }
    }
    let options = options.expect("a request_permission must reach the ACP client");
    let names: Vec<String> = options.into_iter().map(|o| o.name).collect();
    assert_eq!(names, vec!["Claude".to_string(), "Cursor".to_string()]);
}

/// Free-prompting sessions pause per turn at `WaitingForInput` with no `WorkflowComplete`, so the
/// only turn-boundary signal is a `ModeChanged` carrying `awaiting_open_answer = true`. The ACP
/// service must translate that into a `PromptResponse(EndTurn)` for the in-flight prompt, so a
/// turn-based ACP client can send its next prompt instead of hanging.
#[tokio::test]
async fn acp_session_emits_end_turn_at_a_free_prompting_turn_boundary() {
    use tddy_presenter::{AppMode, ModeChangedDetails};
    use tddy_service_acp::proto::{
        acp_agent_message, acp_client_message, content_block, AcpAgentMessage, AcpClientMessage,
        ContentBlock, InitializeRequest, PromptRequest, StopReason, TextContent,
    };

    let (event_tx, view_factory, _presenter) = a_running_presenter();
    let surface = session_view_adapter_surface(vec![], view_factory);

    let rpc = |msg: AcpClientMessage| RpcMessage {
        payload: msg.encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    };

    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    tx.send(rpc(AcpClientMessage {
        id: 1,
        msg: Some(acp_client_message::Msg::Initialize(
            InitializeRequest::default(),
        )),
    }))
    .await
    .unwrap();
    // A prompt sets the in-flight prompt id (5) that the turn boundary must echo back.
    tx.send(rpc(AcpClientMessage {
        id: 5,
        msg: Some(acp_client_message::Msg::Prompt(PromptRequest {
            session_id: None,
            prompt: vec![ContentBlock {
                block: Some(content_block::Block::Text(TextContent {
                    text: "do it".into(),
                })),
            }],
        })),
    }))
    .await
    .unwrap();

    let handle = RpcBridge::new(surface)
        .start_bidi_stream(
            "tddy.acp.v1.AcpService",
            "Session",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("route AcpService/Session");
    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected streaming"),
    };

    // Let the inbound task process initialize + prompt (so pending prompt id = 5 is set) before
    // we broadcast the boundary.
    tokio::time::sleep(Duration::from_millis(150)).await;

    // A free-prompting turn boundary: mode back to Running with awaiting_open_answer = true.
    event_tx
        .send(PresenterEvent::ModeChanged(ModeChangedDetails {
            mode: AppMode::Running,
            plan_refinement_pending: false,
            skills_project_root: None,
            awaiting_open_answer: true,
        }))
        .expect("broadcast turn boundary");

    // Then — a PromptResponse(EndTurn) echoing the in-flight prompt id (5) arrives.
    let mut got = None;
    for _ in 0..40 {
        let m = match tokio::time::timeout(Duration::from_millis(300), output_rx.recv()).await {
            Ok(Some(Ok(bytes))) => AcpAgentMessage::decode(&bytes[..]).expect("decode"),
            _ => break,
        };
        if let Some(acp_agent_message::Msg::Prompt(resp)) = m.msg {
            got = Some((m.id, resp.stop_reason));
            break;
        }
    }
    let (id, stop_reason) = got.expect("a PromptResponse must arrive at the turn boundary");
    assert_eq!(id, 5, "PromptResponse must echo the in-flight prompt id");
    assert_eq!(stop_reason, StopReason::EndTurn as i32);
}

/// The PR-Stack Chat Screen's whole point is seeing the agent talk. A live
/// `PresenterEvent::AgentOutput` broadcast after a View connects must be forwarded through the
/// session surface as an `AgentOutput` `ServerMessage` — the streaming that the retired daemon
/// path failed to deliver (its `AgentOutputSink` was lost across threads).
#[tokio::test]
async fn session_surface_streams_live_agent_output_to_a_remote_view() {
    // Given — a running Presenter exposed through the session RPC surface, with a View connected
    let (event_tx, view_factory, _presenter) = a_running_presenter();
    let surface = session_view_adapter_surface(vec![], view_factory);

    let (tx, rx) = tokio_mpsc::channel::<RpcMessage>(64);
    // Eager open frame (no intent) opens the stream / `connect_view` without submitting anything.
    tx.send(RpcMessage {
        payload: ClientMessage { intent: None }.encode_to_vec(),
        metadata: RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    })
    .await
    .unwrap();

    let handle = RpcBridge::new(surface)
        .start_bidi_stream(
            "tddy.v1.TddyRemote",
            "Stream",
            tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
            rx,
        )
        .await
        .expect("session surface must route tddy.v1.TddyRemote/Stream to the Presenter");
    let mut output_rx = match handle.output {
        ResponseBody::Streaming(rx) => rx,
        ResponseBody::Complete(_) => panic!("expected a streaming response body"),
    };

    // When — the Presenter broadcasts a live agent-output chunk after the View connected.
    // The forwarder subscribes asynchronously inside the spawned stream task, so re-emit the
    // marker on each poll until the connected View observes it (or a short deadline passes).
    let marker = "LIVE-AGENT-OUTPUT-MARKER-42";
    let mut received = false;
    for _ in 0..50 {
        let _ = event_tx.send(PresenterEvent::AgentOutput(marker.to_string()));
        if let Ok(Some(Ok(bytes))) =
            tokio::time::timeout(Duration::from_millis(100), output_rx.recv()).await
        {
            let msg = ServerMessage::decode(&bytes[..]).expect("decode ServerMessage");
            if let Some(server_message::Event::AgentOutput(a)) = msg.event {
                if a.text.contains(marker) {
                    received = true;
                    break;
                }
            }
        }
    }

    // Then — the live agent output reaches the View as an AgentOutput ServerMessage
    assert!(
        received,
        "a live PresenterEvent::AgentOutput must stream through the session surface to the View"
    );
}
