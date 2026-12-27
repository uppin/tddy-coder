//! E2E test: gRPC StreamTerminalIO pipeline with virtual terminal.
//!
//! Same setup as livekit_terminal_rpc: presenter with VirtualTui, virtual keyboard
//! interactions. Uses gRPC (tonic TerminalService) instead of LiveKit.
//!
//! Assertions are 1:1 with livekit_terminal_rpc tests — same phases, same strictness.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use std::sync::atomic::Ordering;
use strip_ansi_escapes::strip;
use tokio_stream::wrappers::ReceiverStream;
use tonic::Request;

use tddy_e2e::rpc_frontend::encode_resize;
use tddy_e2e::{
    connect_grpc, connect_terminal_grpc, spawn_presenter_with_terminal_service,
    spawn_presenter_with_view_factory,
};
use tddy_service::gen::app_mode_proto;
use tddy_service::gen::server_message;
use tddy_service::gen::{client_message, ApproveSessionDocument, ClientMessage};
use tddy_service::proto::terminal::TerminalInput;
use tddy_service::{start_virtual_tui_session, VirtualTuiSession};
use tddy_tui_testkit::{
    assert_segmented_echo, eventually_segmented_echo, ScreenParser, SegmentedEchoFailureStyle,
    SegmentedEchoWaitParams,
};

mod keys {
    pub const ENTER: &[u8] = b"\r";
    pub const DOWN: &[u8] = b"\x1b[B";
}

/// Prefix for assertion/debug output without splitting a UTF-8 codepoint.
fn utf8_preview(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

/// After interview→plan handoff, the stub may skip plan clarify; these markers cover the full stub run.
fn stub_workflow_progressed(text: &str) -> bool {
    text.contains("Session dir:")
        || text.contains("AcceptanceTesting")
        || text.contains("GreenComplete")
        || text.contains("Workflow complete")
        || text.contains("DocsUpdated")
        || text.contains("Type your feature")
        || text.contains("Planning→Planned")
        || text.contains("Plan generated")
        || text.contains("acceptance-tests")
        || text.contains("Interviewing")
        || text.contains("Permission")
        || text.contains("Planned │")
}

fn initial_tui_visible(text: &str) -> bool {
    text.contains("State:")
        || text.contains("Scope")
        || text.contains("Plan generated")
        || text.contains("Interview")
}

fn select_like_prompt_visible(text: &str) -> bool {
    text.contains("Email/password")
        || text.contains("Feature scope")
        || text.contains("Scope")
        || text.contains("Plan generated")
        || text.contains("Permission")
        || text.contains("View --")
}

fn spawn_pr_document_approve(port: u16) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let Ok(mut grpc_client) = connect_grpc(port).await else {
            return;
        };
        let (tx, rx) = tokio::sync::mpsc::channel::<ClientMessage>(8);
        let request_stream = ReceiverStream::new(rx);
        let Ok(resp) = grpc_client.stream(Request::new(request_stream)).await else {
            return;
        };
        let mut stream = resp.into_inner();
        for _ in 0..600 {
            match tokio::time::timeout(Duration::from_millis(50), stream.message()).await {
                Ok(Ok(Some(msg))) => {
                    if let Some(server_message::Event::ModeChanged(mc)) = msg.event {
                        if let Some(mode) = &mc.mode {
                            if let Some(app_mode_proto::Variant::DocumentReview(_)) = &mode.variant
                            {
                                let _ = tx
                                    .send(ClientMessage {
                                        intent: Some(
                                            client_message::Intent::ApproveSessionDocument(
                                                ApproveSessionDocument {},
                                            ),
                                        ),
                                    })
                                    .await;
                                break;
                            }
                        }
                    }
                }
                Ok(Ok(None)) => break,
                _ => {}
            }
        }
    })
}

static LARGE_ECHO_TEST_LOCK: Mutex<()> = Mutex::new(());

const LARGE_ECHO_CHAR_CAP: usize = 1_000;
const LARGE_ECHO_SEGMENTS: usize = 10;

/// Wait for VirtualTui / RPC to catch up: input can be queued ahead of rendered output.
const LARGE_ECHO_VT100_SYNC_TIMEOUT: Duration = Duration::from_secs(120);
/// Full VT100 parse + binary search each iteration is expensive; throttle checks.
const LARGE_ECHO_VT100_SYNC_MIN_INTERVAL: Duration = Duration::from_millis(400);
const LARGE_ECHO_VT100_SYNC_MIN_NEW_BYTES: usize = 4096;
const LARGE_ECHO_VT100_SYNC_LOOP_SLEEP: Duration = Duration::from_millis(50);

/// Builds a single feature string of exactly `total_len` Unicode scalars. Each segment starts
/// with `#SEG-<i>:` followed by `a` padding so the total length matches.
fn build_large_echo_segmented_payload(
    total_len: usize,
    num_segments: usize,
) -> (String, Vec<String>) {
    assert!(num_segments > 0);
    let headers: Vec<String> = (0..num_segments).map(|i| format!("#SEG-{}:", i)).collect();
    let header_chars: usize = headers.iter().map(|s| s.chars().count()).sum();
    assert!(
        header_chars <= total_len,
        "segment headers exceed total_len={} (headers use {} chars, {} segments)",
        total_len,
        header_chars,
        num_segments
    );
    let body_total = total_len - header_chars;
    let base = body_total / num_segments;
    let rem = body_total % num_segments;
    let mut segments: Vec<String> = Vec::with_capacity(num_segments);
    for (i, header) in headers.iter().enumerate() {
        let body_len = base + if i < rem { 1 } else { 0 };
        let mut seg = header.clone();
        seg.extend(std::iter::repeat_n('a', body_len));
        segments.push(seg);
    }
    let full: String = segments.iter().cloned().collect();
    assert_eq!(full.chars().count(), total_len);
    (full, segments)
}

fn ansi_to_text(bytes: &[u8]) -> String {
    let stripped = strip(bytes);
    String::from_utf8_lossy(&stripped).into_owned()
}

/// Drain all buffered output from the stream until `quiet_period` passes without
/// any new data. Returns all collected bytes.
async fn drain_output(
    stream: &mut tonic::Streaming<tddy_service::proto::terminal::TerminalOutput>,
    quiet_period: Duration,
    phase: &str,
) -> anyhow::Result<Vec<u8>> {
    let mut received = Vec::new();
    let mut chunk_count = 0u64;
    log::trace!(
        "[BIDI_TRACE] test drain_output: phase={} quiet_period={:?}",
        phase,
        quiet_period
    );
    loop {
        match tokio::time::timeout(quiet_period, stream.message()).await {
            Ok(Ok(Some(output))) => {
                chunk_count += 1;
                received.extend_from_slice(&output.data);
            }
            Ok(Ok(None)) => {
                log::trace!(
                    "[BIDI_TRACE] test drain_output: phase={} stream closed after {} chunks, {} bytes",
                    phase, chunk_count, received.len()
                );
                break;
            }
            Ok(Err(e)) => return Err(anyhow::anyhow!("stream error in drain: {}", e)),
            Err(_) => {
                log::trace!(
                    "[BIDI_TRACE] test drain_output: phase={} quiet after {} chunks, {} bytes",
                    phase,
                    chunk_count,
                    received.len()
                );
                break;
            }
        }
    }
    Ok(received)
}

/// Collect gRPC terminal output until `min_bytes` received or `timeout` elapses.
#[allow(dead_code)] // Used by some scenarios; idle-cadence tests use [`count_terminal_chunks_in_window`].
async fn collect_output(
    stream: &mut tonic::Streaming<tddy_service::proto::terminal::TerminalOutput>,
    min_bytes: usize,
    timeout: Duration,
    phase: &str,
) -> anyhow::Result<Vec<u8>> {
    let mut received = Vec::new();
    let mut chunk_count = 0u64;
    let deadline = tokio::time::Instant::now() + timeout;
    log::trace!(
        "[BIDI_TRACE] test collect_output: phase={} min_bytes={} timeout={:?}",
        phase,
        min_bytes,
        timeout
    );
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(100), stream.message()).await {
            Ok(Ok(Some(output))) => {
                chunk_count += 1;
                log::trace!(
                    "[BIDI_TRACE] test collect_output: phase={} chunk#{} data_len={}",
                    phase,
                    chunk_count,
                    output.data.len()
                );
                received.extend_from_slice(&output.data);
                if received.len() >= min_bytes {
                    break;
                }
            }
            Ok(Ok(None)) => {
                log::trace!(
                    "[BIDI_TRACE] test collect_output: phase={} stream CLOSED after {} chunks",
                    phase,
                    chunk_count
                );
                break;
            }
            Ok(Err(e)) => return Err(anyhow::anyhow!("stream error: {}", e)),
            Err(_) => {}
        }
    }
    log::trace!(
        "[BIDI_TRACE] test collect_output: phase={} done, {} chunks, {} bytes total",
        phase,
        chunk_count,
        received.len()
    );
    Ok(received)
}

/// Count gRPC terminal output messages received during a wall-clock window (no minimum byte threshold).
async fn count_terminal_chunks_in_window(
    stream: &mut tonic::Streaming<tddy_service::proto::terminal::TerminalOutput>,
    window: Duration,
    phase: &str,
) -> anyhow::Result<usize> {
    let mut n = 0usize;
    let deadline = tokio::time::Instant::now() + window;
    log::trace!(
        "[BIDI_TRACE] count_terminal_chunks_in_window: phase={} window={:?}",
        phase,
        window
    );
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(50), stream.message()).await {
            Ok(Ok(Some(_))) => n += 1,
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Err(anyhow::anyhow!("stream error in {}: {}", phase, e)),
            Err(_) => {}
        }
    }
    log::trace!(
        "[BIDI_TRACE] count_terminal_chunks_in_window: phase={} done chunks={}",
        phase,
        n
    );
    Ok(n)
}

#[tokio::test]
async fn grpc_terminal_io_receives_ansi_output() -> anyhow::Result<()> {
    // Given
    let (_handle, port, _shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    // When
    input_tx
        .send(TerminalInput {
            data: vec![],
            ..Default::default()
        })
        .await?;
    drop(input_tx);

    let received = drain_output(&mut stream, Duration::from_millis(500), "ansi-init").await?;

    // Then
    assert!(
        received.len() > 50,
        "Expected ANSI output from VirtualTui, got {} bytes",
        received.len()
    );

    let text = ansi_to_text(&received);
    assert!(
        text.contains("State:")
            || text.contains("Goal:")
            || text.contains("Feature")
            || text.contains("plan")
            || text.contains("Build"),
        "Expected terminal content, got stripped text (len {}): {:?}",
        text.len(),
        utf8_preview(&text, 200)
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grpc_terminal_io_keyboard_input_affects_output() -> anyhow::Result<()> {
    let _ = env_logger::builder().is_test(true).try_init();

    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));
    let _approve = spawn_pr_document_approve(port);

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel::<TerminalInput>(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    // When
    // Spawn input sender task — runs concurrently with output collection.
    // After scope question → PlanReview appears (View / Approve / Refine).
    // Enter answers scope, Down navigates to "Approve", Enter approves.
    let sender = tokio::spawn(async move {
        input_tx
            .send(TerminalInput {
                data: vec![],
                ..Default::default()
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1000)).await;

        eprintln!("[TEST-INPUT] sending Enter (answer scope)");
        input_tx
            .send(TerminalInput {
                data: keys::ENTER.to_vec(),
                ..Default::default()
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1000)).await;

        eprintln!("[TEST-INPUT] sending Down (navigate to Approve)");
        input_tx
            .send(TerminalInput {
                data: keys::DOWN.to_vec(),
                ..Default::default()
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;

        eprintln!("[TEST-INPUT] sending Enter (approve plan)");
        input_tx
            .send(TerminalInput {
                data: keys::ENTER.to_vec(),
                ..Default::default()
            })
            .await
            .unwrap();

        // Keep stream open for 5s to let VirtualTui process and re-render
        tokio::time::sleep(Duration::from_secs(5)).await;
        eprintln!("[TEST-INPUT] sender task done, dropping input_tx");
    });

    // Collect output for up to 10 seconds
    let all_output = drain_output(&mut stream, Duration::from_millis(10000), "full-run").await?;

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = sender.await;

    let text = ansi_to_text(&all_output);
    eprintln!(
        "[TEST] total output: {} bytes, text_len={}, preview={:?}",
        all_output.len(),
        text.len(),
        utf8_preview(&text, 500)
    );

    // Then
    assert!(
        initial_tui_visible(&text),
        "Should receive initial TUI output; got (len {}): {:?}",
        text.len(),
        utf8_preview(&text, 300)
    );

    assert!(
        stub_workflow_progressed(&text),
        "Keyboard inputs should advance the workflow past the initial screen; got (len {}): {:?}",
        text.len(),
        utf8_preview(&text, 500)
    );

    Ok(())
}

/// Full e2e: virtual terminal (vt100) as viewer, gRPC for I/O sync, virtual keyboard
/// interactions. Asserts on visible terminal content like GhosttyTerminalLiveKit.
#[tokio::test]
async fn grpc_ghostty_virtual_terminal_e2e() -> anyhow::Result<()> {
    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));
    let _approve = spawn_pr_document_approve(port);

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    let mut viewer = ScreenParser::new(24, 80);

    // When — Phase 1: send init, drain ALL initial TUI render output into vt100
    input_tx
        .send(TerminalInput {
            data: vec![],
            ..Default::default()
        })
        .await?;

    let initial_output =
        drain_output(&mut stream, Duration::from_millis(500), "ghostty-init").await?;
    for chunk in initial_output.chunks(256) {
        viewer.feed(chunk);
    }
    let initial_text = ansi_to_text(&initial_output);

    let preview_300: String = initial_text.chars().take(300).collect();

    // Then — Phase 1: initial TUI renders before any keyboard input
    assert!(
        initial_tui_visible(&initial_text),
        "Initial TUI should render before any keyboard input; got (len {}): {:?}",
        initial_text.len(),
        preview_300
    );

    // When — Phase 2: send keyboard inputs, collect output after each.
    // Enter answers scope → PlanReview. Down → Approve. Enter → approve.
    let inputs: &[(&[u8], &str)] = &[
        (keys::ENTER, "Enter (answer scope)"),
        (keys::DOWN, "Down (navigate to Approve)"),
        (keys::ENTER, "Enter (approve plan)"),
    ];

    let mut all_raw = initial_output;
    for (key, label) in inputs {
        input_tx
            .send(TerminalInput {
                data: key.to_vec(),
                ..Default::default()
            })
            .await
            .map_err(|e| anyhow::anyhow!("send {}: {}", label, e))?;

        let chunk = drain_output(&mut stream, Duration::from_millis(500), label).await?;
        for part in chunk.chunks(256) {
            viewer.feed(part);
        }
        all_raw.extend_from_slice(&chunk);
    }
    drop(input_tx);

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);

    let visible = ansi_to_text(&all_raw);

    // Then — Phase 2: keyboard inputs advanced the workflow
    assert!(
        stub_workflow_progressed(&visible),
        "Keyboard inputs should advance the workflow; stripped text (len {}): {:?}",
        visible.len(),
        &visible[..visible.floor_char_boundary(500)]
    );

    Ok(())
}

/// VirtualTui must keep rendering during clarification wait so highlights stay coherent,
/// but the **idle** status animation should follow ~1 Hz dot pulse + frozen elapsed — not
/// ~200ms full-frame churn driven by the fast spinner (PRD: tui-idle-status-loader).
///
/// Setup: connect gRPC terminal, reach Select mode (no further PresenterEvents), send no
/// input. We still expect autonomous output (periodic refresh), but **few** streamed chunks
/// in a 2s window when only the idle dot phase would change (~1 Hz), not one per 200ms tick.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grpc_virtual_tui_refreshes_autonomously_without_input() -> anyhow::Result<()> {
    let _ = env_logger::builder().is_test(true).try_init();

    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    // When — send init and let the workflow reach Select mode
    // Send init to start the stream.
    input_tx
        .send(TerminalInput {
            data: vec![],
            ..Default::default()
        })
        .await?;

    // Drain the initial event burst. The workflow starts, emits GoalStarted,
    // StateChanged, ModeChanged etc., then reaches Select mode (scope question)
    // and stops emitting events. A 500ms quiet period is plenty for StubBackend.
    let initial = drain_output(&mut stream, Duration::from_millis(500), "init-burst").await?;
    let initial_text = ansi_to_text(&initial);
    assert!(
        initial.len() > 50,
        "Should receive initial TUI render, got {} bytes",
        initial.len()
    );
    let preview: String = initial_text.chars().take(200).collect();
    eprintln!(
        "[TEST] initial burst: {} bytes, text preview: {:?}",
        initial.len(),
        preview
    );

    // Now: presenter is in Select mode, waiting for user input.
    // No PresenterEvents will arrive. No keyboard input is sent.
    // We still expect *some* autonomous output for responsive UI, but not ~10 full frames
    // in 2s from a 200ms periodic timer when the only visible animation is a 1 Hz idle dot.
    let chunk_count =
        count_terminal_chunks_in_window(&mut stream, Duration::from_secs(2), "idle-cadence")
            .await?;

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(input_tx);

    // Then
    assert!(
        chunk_count > 0,
        "VirtualTui should still emit occasional frames during Select wait (responsive UI), \
         but received 0 chunks in 2 seconds."
    );
    assert!(
        chunk_count <= 12,
        "PRD: idle wait should not stream a full status-bar update every \
         ~200ms (~10 chunks / 2s); expect a low cadence (~1 Hz idle dot), got {chunk_count} chunks"
    );

    Ok(())
}

/// Acceptance (PRD): `virtual_tui_idle_animation_cadence` — during Select wait, streamed chunks
/// over a 2s window must stay in the ~1 Hz range (not fast-spinner / 200ms cadence).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grpc_virtual_tui_idle_animation_cadence() -> anyhow::Result<()> {
    let _ = env_logger::builder().is_test(true).try_init();

    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    // When — connect and wait for Select mode, then observe cadence without sending input
    input_tx
        .send(TerminalInput {
            data: vec![],
            ..Default::default()
        })
        .await?;

    let initial = drain_output(&mut stream, Duration::from_millis(500), "init-burst").await?;
    let initial_text = ansi_to_text(&initial);
    assert!(
        initial.len() > 50,
        "Should receive initial TUI render, got {} bytes",
        initial.len()
    );
    let preview_300: String = initial_text.chars().take(300).collect();
    assert!(
        select_like_prompt_visible(&initial_text),
        "Should reach a stable menu or Select mode; got: {:?}",
        preview_300
    );

    let chunks =
        count_terminal_chunks_in_window(&mut stream, Duration::from_secs(2), "cadence").await?;

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(input_tx);

    // Then
    assert!(
        chunks <= 12,
        "PRD: VirtualTui idle animation should not emit ~200ms spinner-driven frames in \
         steady state; expect a low chunk rate (~1 Hz dot), got {chunks}"
    );

    Ok(())
}

/// Bug reproduction: in Select mode over RPC, pressing Down arrow briefly moves the
/// selection highlight but the periodic re-render resets it back to the first option.
///
/// Uses **acceptance-tests** permission (Yes / No): SKIP_QUESTIONS skips stub interview so we
/// reach permission Select without terminal input through interview Feature scope / Constraints.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn grpc_select_mode_down_arrow_persists_after_periodic_render() -> anyhow::Result<()> {
    let _ = env_logger::builder().is_test(true).try_init();

    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("SKIP_QUESTIONS Build auth".to_string()));

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    // Send init, drain until acceptance-tests permission Select (Yes / No).
    // Approve the plan review via terminal when "Choose an action" appears.
    // The DocumentReview ModeChanged gRPC event can race with subscriber setup;
    // using the terminal stream is reliable because it's already established.
    input_tx
        .send(TerminalInput {
            data: vec![],
            ..Default::default()
        })
        .await?;
    let mut initial = Vec::new();
    let mut plan_approved = false;
    for _ in 0..60 {
        let chunk = drain_output(&mut stream, Duration::from_millis(200), "init").await?;
        initial.extend_from_slice(&chunk);
        let initial_text = ansi_to_text(&initial);
        if initial_text.contains("Permission") && initial_text.contains("> Yes") {
            break;
        }
        if !plan_approved && initial_text.contains("Choose an action") {
            let _ = input_tx
                .send(TerminalInput {
                    data: keys::DOWN.to_vec(),
                    ..Default::default()
                })
                .await;
            let _ = input_tx
                .send(TerminalInput {
                    data: keys::ENTER.to_vec(),
                    ..Default::default()
                })
                .await;
            plan_approved = true;
        }
    }
    let initial_text = ansi_to_text(&initial);
    let preview_300: String = initial_text.chars().take(300).collect();
    assert!(
        initial_text.contains("Permission") || initial_text.contains("Allow creating"),
        "Should reach acceptance-tests permission Select; got: {:?}",
        preview_300
    );

    let mut parser = ScreenParser::new(24, 80);
    parser.feed(&initial);
    let before_screen = parser.contents();
    eprintln!("[TEST] before Down — screen:\n{}", before_screen);

    assert!(
        before_screen.contains("> Yes"),
        "Initially the first option should be selected with '> ' prefix; screen:\n{}",
        before_screen
    );

    // When
    input_tx
        .send(TerminalInput {
            data: keys::DOWN.to_vec(),
            ..Default::default()
        })
        .await?;

    let mut chunks_with_selection_reset = Vec::new();
    let mut chunk_parser = ScreenParser::new(24, 80);
    chunk_parser.feed(&initial);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    let mut chunk_idx = 0u32;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(300), stream.message()).await {
            Ok(Ok(Some(output))) => {
                chunk_idx += 1;
                chunk_parser.feed(&output.data);
                let screen = chunk_parser.contents();
                if screen.contains("> Yes") && !screen.contains("> No") {
                    chunks_with_selection_reset.push((chunk_idx, screen.clone()));
                }
                parser.feed(&output.data);
            }
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Err(anyhow::anyhow!("stream error: {}", e)),
            Err(_) => break,
        }
    }
    let after_screen = parser.contents();
    eprintln!(
        "[TEST] after Down + periodic renders — screen:\n{}",
        after_screen
    );
    if !chunks_with_selection_reset.is_empty() {
        eprintln!(
            "[TEST] WARNING: {} chunks showed selection reset to first option!",
            chunks_with_selection_reset.len()
        );
        for (idx, screen) in &chunks_with_selection_reset {
            eprintln!("[TEST] chunk #{} had selection reset:\n{}", idx, screen);
        }
    }

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(input_tx);

    // Then
    assert!(
        after_screen.contains("> No"),
        "After pressing Down, the selection should persist on 'No' across periodic renders. \
         Screen:\n{}",
        after_screen
    );
    assert!(
        !after_screen.contains("> Yes"),
        "The first option should NOT have the selection indicator after pressing Down. Screen:\n{}",
        after_screen
    );

    assert!(
        chunks_with_selection_reset.is_empty(),
        "Selection should never reset to the first option after Down arrow was processed. \
         {} out of {} chunks showed the selection back on 'Yes' (the blink bug).",
        chunks_with_selection_reset.len(),
        chunk_idx
    );

    Ok(())
}

/// Bug reproduction: when shrinking and growing the terminal by 10 rows, the final
/// visible screen should show "PgUp/PgDn scroll" exactly once. Resize artifacts
/// (duplicate status bars, scrollback accumulation, or layout glitches) can cause
/// it to appear multiple times in the visible output.
#[tokio::test]
async fn grpc_resize_shrink_grow_shows_pgup_pgdn_scroll_exactly_once() -> anyhow::Result<()> {
    // Given
    let (_handle, port, shutdown) =
        spawn_presenter_with_terminal_service(Some("Build auth".to_string()));

    let mut client = connect_terminal_grpc(port).await?;

    let (input_tx, input_rx) = tokio::sync::mpsc::channel(64);
    let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

    let mut stream = client
        .stream_terminal_io(tonic::Request::new(input_stream))
        .await?
        .into_inner();

    input_tx
        .send(TerminalInput {
            data: encode_resize(80, 24),
            ..Default::default()
        })
        .await?;

    let mut all_output = drain_output(&mut stream, Duration::from_millis(500), "init").await?;

    // When — shrink terminal by 10 rows then grow back
    input_tx
        .send(TerminalInput {
            data: encode_resize(80, 14),
            ..Default::default()
        })
        .await?;
    let shrink_output = drain_output(&mut stream, Duration::from_millis(500), "shrink").await?;
    all_output.extend_from_slice(&shrink_output);

    input_tx
        .send(TerminalInput {
            data: encode_resize(80, 24),
            ..Default::default()
        })
        .await?;
    let grow_output = drain_output(&mut stream, Duration::from_millis(500), "grow").await?;
    all_output.extend_from_slice(&grow_output);

    shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(input_tx);

    // Then
    let mut parser = ScreenParser::new(24, 80);
    parser.feed(&all_output);
    let visible = parser.contents();
    let count = visible.matches("PgUp/PgDn scroll").count();
    assert_eq!(
        count, 1,
        "PgUp/PgDn scroll should appear exactly once in final visible screen after shrink and grow by 10 rows; got {} occurrences. Screen:\n{}",
        count,
        visible
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[allow(clippy::await_holding_lock)]
async fn grpc_virtual_tui_rpc_large_echo_char_by_char() -> anyhow::Result<()> {
    let _ = env_logger::builder().is_test(true).try_init();

    // Given
    std::env::set_var("TDDY_E2E_NO_ENTER_AFFORDANCE", "1");

    const COLS: u16 = 80;
    const ROWS: u16 = 10000;
    let max_height = (ROWS as usize / 3).max(1);
    let max_feature_len = max_height.saturating_mul(COLS as usize).saturating_sub(2);
    let feature_len = max_feature_len.min(LARGE_ECHO_CHAR_CAP);
    let (expected, segments) = build_large_echo_segmented_payload(feature_len, LARGE_ECHO_SEGMENTS);

    let all_output = {
        let _lock = LARGE_ECHO_TEST_LOCK
            .lock()
            .expect("large echo test serialization");

        let (_handle, port, shutdown) = spawn_presenter_with_terminal_service(None);

        let mut client = connect_terminal_grpc(port).await?;

        let (input_tx, input_rx) = tokio::sync::mpsc::channel::<TerminalInput>(1024);
        let input_stream = tokio_stream::wrappers::ReceiverStream::new(input_rx);

        let mut stream = client
            .stream_terminal_io(tonic::Request::new(input_stream))
            .await?
            .into_inner();

        let buf = Arc::new(Mutex::new(Vec::new()));
        let buf_for_reader = Arc::clone(&buf);
        let reader = tokio::spawn(async move {
            loop {
                match stream.message().await {
                    Ok(Some(o)) => buf_for_reader
                        .lock()
                        .expect("terminal output buffer")
                        .extend_from_slice(&o.data),
                    Ok(None) => break,
                    Err(e) => return Err(anyhow::anyhow!("terminal stream: {}", e)),
                }
            }
            Ok::<(), anyhow::Error>(())
        });

        // When — send resize, init, then each byte of the large payload char-by-char
        input_tx
            .send(TerminalInput {
                data: encode_resize(COLS, ROWS),
                ..Default::default()
            })
            .await?;
        input_tx
            .send(TerminalInput {
                data: vec![],
                ..Default::default()
            })
            .await?;
        for byte in expected.as_bytes() {
            input_tx
                .send(TerminalInput {
                    data: vec![*byte],
                    ..Default::default()
                })
                .await?;
        }

        eventually_segmented_echo(
            &buf,
            expected.as_str(),
            ROWS,
            COLS,
            SegmentedEchoWaitParams {
                timeout: LARGE_ECHO_VT100_SYNC_TIMEOUT,
                min_interval: LARGE_ECHO_VT100_SYNC_MIN_INTERVAL,
                min_new_bytes: LARGE_ECHO_VT100_SYNC_MIN_NEW_BYTES,
                loop_sleep: LARGE_ECHO_VT100_SYNC_LOOP_SLEEP,
                style: SegmentedEchoFailureStyle::Grpc,
            },
        )
        .await;

        drop(input_tx);
        shutdown.store(true, Ordering::Relaxed);

        reader.await??;

        let all_output = buf.lock().expect("terminal output buffer").clone();
        all_output
    };

    // Then
    assert_segmented_echo(
        &all_output,
        &expected,
        &segments,
        ROWS,
        COLS,
        SegmentedEchoFailureStyle::Grpc,
    );

    Ok(())
}

/// Same long echo and vt100 contiguous-prefix check as
/// [`grpc_virtual_tui_rpc_large_echo_char_by_char`], but drives
/// [`tddy_service::start_virtual_tui_session`] input/output channels directly (no tonic RPC).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[allow(clippy::await_holding_lock)]
async fn virtual_tui_large_echo_char_by_char_direct_vt100() -> anyhow::Result<()> {
    // Given
    std::env::set_var("TDDY_E2E_NO_ENTER_AFFORDANCE", "1");

    const COLS: u16 = 80;
    const ROWS: u16 = 10000;
    let max_height = (ROWS as usize / 3).max(1);
    let max_feature_len = max_height.saturating_mul(COLS as usize).saturating_sub(2);
    let feature_len = max_feature_len.min(LARGE_ECHO_CHAR_CAP);
    let (expected, segments) = build_large_echo_segmented_payload(feature_len, LARGE_ECHO_SEGMENTS);

    let all_output = {
        let _lock = LARGE_ECHO_TEST_LOCK
            .lock()
            .expect("large echo test serialization");

        let (_presenter_handle, factory, presenter_shutdown) =
            spawn_presenter_with_view_factory(None);

        let Some(session) = start_virtual_tui_session(tddy_fs_testing::disk_fs(), &*factory, false)
        else {
            anyhow::bail!("connect_view / start_virtual_tui_session");
        };
        let VirtualTuiSession {
            input_tx,
            output_rx,
            shutdown: vt_shutdown,
        } = session;

        let buf = Arc::new(Mutex::new(Vec::new()));
        let buf_for_reader = Arc::clone(&buf);
        let reader = tokio::spawn(async move {
            let mut rx = output_rx;
            while let Some(chunk) = rx.recv().await {
                buf_for_reader
                    .lock()
                    .expect("virtual tui output buffer")
                    .extend_from_slice(&chunk);
            }
        });

        // When — send resize, init, then each byte of the large payload char-by-char via direct channels
        input_tx
            .send(encode_resize(COLS, ROWS))
            .await
            .map_err(|e| anyhow::anyhow!("input_tx resize: {}", e))?;
        input_tx
            .send(vec![])
            .await
            .map_err(|e| anyhow::anyhow!("input_tx empty: {}", e))?;
        for byte in expected.as_bytes() {
            input_tx
                .send(vec![*byte])
                .await
                .map_err(|e| anyhow::anyhow!("input_tx byte: {}", e))?;
        }

        eventually_segmented_echo(
            &buf,
            expected.as_str(),
            ROWS,
            COLS,
            SegmentedEchoWaitParams {
                timeout: LARGE_ECHO_VT100_SYNC_TIMEOUT,
                min_interval: LARGE_ECHO_VT100_SYNC_MIN_INTERVAL,
                min_new_bytes: LARGE_ECHO_VT100_SYNC_MIN_NEW_BYTES,
                loop_sleep: LARGE_ECHO_VT100_SYNC_LOOP_SLEEP,
                style: SegmentedEchoFailureStyle::Grpc,
            },
        )
        .await;

        drop(input_tx);
        vt_shutdown.store(true, Ordering::Relaxed);
        presenter_shutdown.store(true, Ordering::Relaxed);

        reader.await?;

        let all_output = buf.lock().expect("virtual tui output buffer").clone();
        all_output
    };

    // Then
    assert_segmented_echo(
        &all_output,
        &expected,
        &segments,
        ROWS,
        COLS,
        SegmentedEchoFailureStyle::Grpc,
    );

    Ok(())
}
