//! E2E test: LiveKit StreamTerminalIO RPC pipeline with virtual terminal.
//!
//! Mimics tddy-web behaviour: connects via LiveKit, uses a virtual terminal as viewer
//! (receives ANSI output, sends keyboard/mouse input). Asserts on content after
//! keyboard operations to verify the entire RPC pipeline works.
//!
//! Requires: LIVEKIT_TESTKIT_WS_URL (e.g. ws://127.0.0.1:32971)

mod livekit_tests {
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use livekit::prelude::*;
    use prost::Message;
    use serial_test::serial;
    use strip_ansi_escapes::strip;
    use tddy_livekit::{LiveKitParticipant, RpcClient};
    use tddy_livekit_testkit::LiveKitTestkit;
    use tddy_service::proto::terminal::{TerminalInput, TerminalOutput};
    use tddy_service::{TerminalServiceServer, TerminalServiceVirtualTui};
    use tddy_tui_testkit::{
        assert_segmented_echo, eventually_segmented_echo, ScreenParser, SegmentedEchoFailureStyle,
        SegmentedEchoWaitParams,
    };

    const SERVER_IDENTITY: &str = "server";
    const CLIENT_IDENTITY: &str = "client";
    const PARTICIPANT_TIMEOUT: Duration = Duration::from_secs(10);

    mod keys {
        pub const ENTER: &[u8] = b"\r";
        pub const DOWN: &[u8] = b"\x1b[B";
    }

    fn ansi_to_text(bytes: &[u8]) -> String {
        let stripped = strip(bytes);
        String::from_utf8_lossy(&stripped).into_owned()
    }

    /// Prefix for assertion/debug output without splitting a UTF-8 codepoint.
    fn utf8_preview(s: &str, max_chars: usize) -> String {
        s.chars().take(max_chars).collect()
    }

    /// After interview→plan handoff, the stub may skip plan clarify; these markers cover the full stub run.
    /// Kept 1:1 with `grpc_terminal_rpc` (see that file's header: same assertions, same strictness).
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

    async fn wait_for_participant(
        room: &Room,
        events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
        identity: &str,
    ) -> anyhow::Result<()> {
        let target: ParticipantIdentity = identity.to_string().into();
        if room.remote_participants().contains_key(&target) {
            return Ok(());
        }
        tokio::time::timeout(PARTICIPANT_TIMEOUT, async {
            while let Some(event) = events.recv().await {
                if let RoomEvent::ParticipantConnected(p) = event {
                    if p.identity() == target {
                        return;
                    }
                }
            }
        })
        .await
        .map_err(|_| anyhow::anyhow!("Timed out waiting for participant '{}'", identity))?;
        Ok(())
    }

    #[tokio::test]
    #[serial]
    async fn livekit_terminal_io_receives_ansi_output() -> anyhow::Result<()> {
        // Given
        let livekit = LiveKitTestkit::start().await?;
        let url = livekit.get_ws_url();
        let room_name = &LiveKitTestkit::unique_room("terminal-rpc-receive-test");

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let (_presenter_handle, factory, _shutdown) =
            tddy_e2e::spawn_presenter_with_view_connection_factory(Some("Build auth".to_string()));

        let terminal_service =
            TerminalServiceVirtualTui::new(tddy_fs_testing::disk_fs(), factory, false);

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            TerminalServiceServer::new(terminal_service),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        // When — client opens a StreamTerminalIO server-stream with empty init
        let request = TerminalInput {
            data: vec![],
            ..Default::default()
        };
        let request_bytes = request.encode_to_vec();

        let mut rx = rpc_client
            .call_server_stream(
                "terminal.TerminalService",
                "StreamTerminalIO",
                request_bytes,
            )
            .await
            .map_err(|e| anyhow::anyhow!("StreamTerminalIO: {}", e))?;

        let mut received = Vec::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);

        while tokio::time::Instant::now() < deadline {
            if let Ok(Some(Ok(bytes))) =
                tokio::time::timeout(Duration::from_millis(100), rx.recv()).await
            {
                let output = TerminalOutput::decode(&bytes[..])?;
                received.extend_from_slice(&output.data);
            }
            if received.len() > 100 {
                break;
            }
        }

        server_handle.abort();

        // Then — client receives ANSI output containing recognisable TUI content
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
            &text[..text.floor_char_boundary(200)]
        );

        Ok(())
    }

    /// Drain all buffered output from the LiveKit stream until `quiet_period` passes
    /// without any new data. Returns all collected bytes.
    ///
    /// The first chunk is waited on far longer than the quiet period: the workflow's
    /// opening render takes seconds to cross the room, while once frames are flowing
    /// the quiet period only has to separate one phase's burst from the next — and
    /// stay under the VirtualTui's ~1 Hz autonomous repaint, which otherwise keeps
    /// the stream permanently un-quiet.
    async fn drain_output(
        rx: &mut tokio::sync::mpsc::Receiver<Result<Vec<u8>, tddy_rpc::Status>>,
        quiet_period: Duration,
        phase: &str,
    ) -> anyhow::Result<Vec<u8>> {
        let mut received = Vec::new();
        let mut chunk_count = 0u64;
        loop {
            let wait = if received.is_empty() {
                Duration::from_secs(30)
            } else {
                quiet_period
            };
            match tokio::time::timeout(wait, rx.recv()).await {
                Ok(Some(Ok(bytes))) => {
                    chunk_count += 1;
                    let output = TerminalOutput::decode(&bytes[..])?;
                    received.extend_from_slice(&output.data);
                }
                Ok(Some(Err(e))) => return Err(anyhow::anyhow!("stream error in drain: {}", e)),
                Ok(None) => {
                    eprintln!(
                        "[BIDI_TRACE] livekit drain_output: phase={} stream closed after {} chunks, {} bytes",
                        phase, chunk_count, received.len()
                    );
                    break;
                }
                Err(_) => {
                    eprintln!(
                        "[BIDI_TRACE] livekit drain_output: phase={} quiet after {} chunks, {} bytes",
                        phase, chunk_count, received.len()
                    );
                    break;
                }
            }
        }
        Ok(received)
    }

    #[tokio::test]
    #[serial]
    async fn livekit_terminal_io_keyboard_input_affects_output() -> anyhow::Result<()> {
        let _ = env_logger::builder().is_test(true).try_init();

        // Given
        let livekit = LiveKitTestkit::start().await?;
        let url = livekit.get_ws_url();
        let room_name = &LiveKitTestkit::unique_room("terminal-rpc-keyboard-test");

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let (_presenter_handle, factory, shutdown) =
            tddy_e2e::spawn_presenter_with_view_connection_factory(Some("Build auth".to_string()));

        let terminal_service =
            TerminalServiceVirtualTui::new(tddy_fs_testing::disk_fs(), factory, false);

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            TerminalServiceServer::new(terminal_service),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        let (mut sender, mut rx) = rpc_client
            .start_bidi_stream("terminal.TerminalService", "StreamTerminalIO")
            .map_err(|e| anyhow::anyhow!("start bidi: {}", e))?;

        // When — Phase 1: send init, wait for LiveKit roundtrip, drain initial TUI output.
        // All sends use end_of_stream=false to keep the bidi session alive —
        // end_of_stream=true would tear down the session before VirtualTui processes
        // the last key (the shutdown propagates through the input chain).
        // The quiet period must stay under the VirtualTui's ~1 Hz autonomous repaint
        // (see grpc_virtual_tui_idle_animation_cadence): at 2-3s the drain never sees
        // quiet and never returns. 500ms is the gRPC twin's value against the same TUI.
        sender
            .send(
                TerminalInput {
                    data: vec![],
                    ..Default::default()
                }
                .encode_to_vec(),
                false,
            )
            .await
            .map_err(|e| anyhow::anyhow!("send init: {}", e))?;

        let initial_output = drain_output(&mut rx, Duration::from_millis(500), "init").await?;
        let initial_text = ansi_to_text(&initial_output);
        eprintln!(
            "[TEST] livekit init: {} bytes, text_len={}, preview={:?}",
            initial_output.len(),
            initial_text.len(),
            utf8_preview(&initial_text, 300)
        );

        // Then — Phase 1: initial TUI renders before any keyboard input
        assert!(
            initial_tui_visible(&initial_text),
            "Initial TUI should render before any keyboard input; got (len {}): {:?}",
            initial_text.len(),
            utf8_preview(&initial_text, 300)
        );

        // When — Phase 2: send keyboard inputs to advance the workflow.
        // Enter answers scope → PlanReview. Down → Approve. Enter → approve.
        let inputs: &[(&[u8], &str)] = &[
            (keys::ENTER, "Enter (answer scope)"),
            (keys::DOWN, "Down (navigate to Approve)"),
            (keys::ENTER, "Enter (approve plan)"),
        ];

        let mut all_output = initial_output;
        for (key, label) in inputs {
            eprintln!("[TEST-INPUT] livekit: sending {}", label);
            sender
                .send(
                    TerminalInput {
                        data: key.to_vec(),
                        ..Default::default()
                    }
                    .encode_to_vec(),
                    false,
                )
                .await
                .map_err(|e| anyhow::anyhow!("send {}: {}", label, e))?;

            let chunk = drain_output(&mut rx, Duration::from_millis(500), label).await?;
            eprintln!(
                "[TEST-INPUT] livekit: '{}' produced {} bytes of output",
                label,
                chunk.len()
            );
            all_output.extend_from_slice(&chunk);
        }

        shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
        server_handle.abort();

        let text = ansi_to_text(&all_output);
        eprintln!(
            "[TEST] livekit total output: {} bytes, text_len={}, preview={:?}",
            all_output.len(),
            text.len(),
            utf8_preview(&text, 500)
        );

        // Then — Phase 2: workflow advanced past the initial screen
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

    /// Mirror of `grpc_virtual_tui_rpc_large_echo_char_by_char` over LiveKit transport.
    ///
    /// Sends 1000 chars as 10 `#SEG-N:` segments byte-by-byte via a LiveKit bidi-stream
    /// connected to `TerminalServiceVirtualTui`. Waits until the full payload appears in
    /// the vt100-parsed VirtualTui output, then asserts all segment markers are visible.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[serial]
    #[allow(clippy::await_holding_lock)]
    async fn livekit_virtual_tui_rpc_large_echo_char_by_char() -> anyhow::Result<()> {
        use tddy_tui_testkit::input_encoding::encode_resize;

        // The Enter affordance overlay paints over the prompt the echo is parsed from;
        // the gRPC twin sets the same flag for the same check.
        std::env::set_var("TDDY_E2E_NO_ENTER_AFFORDANCE", "1");

        let _ = env_logger::builder().is_test(true).try_init();

        // Given
        const COLS: u16 = 80;
        const ROWS: u16 = 10000;
        const TOTAL_LEN: usize = 1000;
        const NUM_SEGMENTS: usize = 10;

        // Build segmented payload: "#SEG-0:aaa…#SEG-1:aaa…" totalling TOTAL_LEN chars.
        let headers: Vec<String> = (0..NUM_SEGMENTS).map(|i| format!("#SEG-{}:", i)).collect();
        let header_chars: usize = headers.iter().map(|s| s.chars().count()).sum();
        let body_total = TOTAL_LEN - header_chars;
        let base = body_total / NUM_SEGMENTS;
        let rem = body_total % NUM_SEGMENTS;
        let segments: Vec<String> = headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let body_len = base + if i < rem { 1 } else { 0 };
                let mut seg = h.clone();
                seg.extend(std::iter::repeat_n('a', body_len));
                seg
            })
            .collect();
        let expected: String = segments.iter().cloned().collect();
        assert_eq!(expected.chars().count(), TOTAL_LEN);

        let livekit = LiveKitTestkit::start().await?;
        let url = livekit.get_ws_url();
        let room_name = &LiveKitTestkit::unique_room("livekit-large-echo-char-by-char");

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let (_presenter_handle, factory, shutdown) =
            tddy_e2e::spawn_presenter_with_view_connection_factory(None);

        let terminal_service = tddy_service::TerminalServiceVirtualTui::new(
            tddy_fs_testing::disk_fs(),
            factory,
            false,
        );

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            tddy_service::TerminalServiceServer::new(terminal_service),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        let (mut sender, mut rx) = rpc_client
            .start_bidi_stream("terminal.TerminalService", "StreamTerminalIO")
            .map_err(|e| anyhow::anyhow!("start bidi: {}", e))?;

        // Background task: collect all TerminalOutput bytes into shared buffer.
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        let buf_for_reader = Arc::clone(&buf);
        let reader = tokio::spawn(async move {
            while let Some(chunk) = rx.recv().await {
                match chunk {
                    Ok(bytes) => {
                        if let Ok(output) =
                            tddy_service::proto::terminal::TerminalOutput::decode(&bytes[..])
                        {
                            buf_for_reader
                                .lock()
                                .expect("output buffer")
                                .extend_from_slice(&output.data);
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        // When — resize terminal, send init, then stream all 1000 chars byte-by-byte
        // Resize to COLS×ROWS so the prompt bar can fit the entire payload.
        sender
            .send(
                TerminalInput {
                    data: encode_resize(COLS, ROWS),
                    ..Default::default()
                }
                .encode_to_vec(),
                false,
            )
            .await
            .map_err(|e| anyhow::anyhow!("send resize: {}", e))?;

        // Send empty init to trigger initial TUI render.
        sender
            .send(
                TerminalInput {
                    data: vec![],
                    ..Default::default()
                }
                .encode_to_vec(),
                false,
            )
            .await
            .map_err(|e| anyhow::anyhow!("send init: {}", e))?;

        // Send expected bytes one by one (char-by-char echo test).
        for byte in expected.as_bytes() {
            sender
                .send(
                    TerminalInput {
                        data: vec![*byte],
                        ..Default::default()
                    }
                    .encode_to_vec(),
                    false,
                )
                .await
                .map_err(|e| anyhow::anyhow!("send byte: {}", e))?;
        }

        // Then — the full segmented echo appears in the vt100-parsed output
        // (120s as in the gRPC twin, so the test reports its own failure before
        // nextest's 180s slow-timeout termination.)
        eventually_segmented_echo(
            &buf,
            &expected,
            ROWS,
            COLS,
            SegmentedEchoWaitParams {
                timeout: Duration::from_secs(120),
                min_interval: Duration::from_millis(400),
                min_new_bytes: 4096,
                loop_sleep: Duration::from_millis(50),
                style: SegmentedEchoFailureStyle::LiveKit,
            },
        )
        .await;

        sender
            .send(
                TerminalInput {
                    data: vec![],
                    ..Default::default()
                }
                .encode_to_vec(),
                true,
            )
            .await
            .ok();
        shutdown.store(true, Ordering::Relaxed);
        server_handle.abort();
        reader.abort();

        let all_output = buf.lock().expect("output buffer").clone();
        assert_segmented_echo(
            &all_output,
            &expected,
            &segments,
            ROWS,
            COLS,
            SegmentedEchoFailureStyle::LiveKit,
        );

        Ok(())
    }

    /// Full e2e: virtual terminal (vt100) as viewer, RPC for I/O sync, virtual keyboard
    /// interactions. Asserts on visible terminal content like GhosttyTerminalLiveKit.
    #[tokio::test]
    #[serial]
    async fn livekit_ghostty_virtual_terminal_e2e() -> anyhow::Result<()> {
        // Given
        let livekit = LiveKitTestkit::start().await?;
        let url = livekit.get_ws_url();
        let room_name = &LiveKitTestkit::unique_room("ghostty-virtual-terminal-e2e");

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let (_presenter_handle, factory, shutdown) =
            tddy_e2e::spawn_presenter_with_view_connection_factory(Some("Build auth".to_string()));

        let terminal_service =
            TerminalServiceVirtualTui::new(tddy_fs_testing::disk_fs(), factory, false);

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            TerminalServiceServer::new(terminal_service),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        let (mut sender, mut rx) = rpc_client
            .start_bidi_stream("terminal.TerminalService", "StreamTerminalIO")
            .map_err(|e| anyhow::anyhow!("start bidi: {}", e))?;

        let mut viewer = ScreenParser::new(24, 80);

        // When — Phase 1: send init, drain initial TUI output
        sender
            .send(
                TerminalInput {
                    data: vec![],
                    ..Default::default()
                }
                .encode_to_vec(),
                false,
            )
            .await
            .map_err(|e| anyhow::anyhow!("send init: {}", e))?;

        let initial_output =
            drain_output(&mut rx, Duration::from_millis(500), "ghostty-init").await?;
        for chunk in initial_output.chunks(256) {
            viewer.feed(chunk);
        }
        let initial_text = ansi_to_text(&initial_output);

        // Then — Phase 1: initial TUI renders before keyboard input
        assert!(
            initial_tui_visible(&initial_text),
            "Initial TUI should render before any keyboard input; got (len {}): {:?}",
            initial_text.len(),
            utf8_preview(&initial_text, 300)
        );

        // When — Phase 2: send keyboard inputs to advance the workflow.
        // Enter answers scope → PlanReview. Down → Approve. Enter → approve.
        let inputs: &[(&[u8], &str)] = &[
            (keys::ENTER, "Enter (answer scope)"),
            (keys::DOWN, "Down (navigate to Approve)"),
            (keys::ENTER, "Enter (approve plan)"),
        ];

        let mut all_raw = initial_output;
        for (key, label) in inputs {
            sender
                .send(
                    TerminalInput {
                        data: key.to_vec(),
                        ..Default::default()
                    }
                    .encode_to_vec(),
                    false,
                )
                .await
                .map_err(|e| anyhow::anyhow!("send {}: {}", label, e))?;

            let chunk = drain_output(&mut rx, Duration::from_millis(500), label).await?;
            for part in chunk.chunks(256) {
                viewer.feed(part);
            }
            all_raw.extend_from_slice(&chunk);
        }

        shutdown.store(true, std::sync::atomic::Ordering::Relaxed);
        server_handle.abort();

        // Then — Phase 2: workflow advanced past the initial screen
        let visible = ansi_to_text(&all_raw);

        assert!(
            stub_workflow_progressed(&visible),
            "Keyboard inputs should advance the workflow; stripped text (len {}): {:?}",
            visible.len(),
            utf8_preview(&visible, 500)
        );

        Ok(())
    }
}
