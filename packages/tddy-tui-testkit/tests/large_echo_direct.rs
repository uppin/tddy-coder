//! A long text typed key by key into the virtual terminal itself, with no RPC between, is echoed whole. The same over gRPC
//! is `a_long_text_typed_key_by_key_is_echoed_whole` in `packages/tddy-e2e/coder/tests/grpc_terminal_rpc.rs`.

mod support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_service::start_virtual_tui_session;
use tddy_tui_testkit::{encode_resize, ScreenParser};
use tokio::time::{timeout_at, Instant};

use support::spawn_stub_presenter;

/// So tall that the prompt never scrolls.
const ROWS: u16 = 10_000;
const COLS: u16 = 80;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_text_typed_key_by_key_is_echoed_whole() {
    // Given a terminal that draws no button over the prompt. The variable is read by this process: the suite has one test.
    std::env::set_var("TDDY_E2E_NO_ENTER_AFFORDANCE", "1");
    let (_handle, factory, shutdown) = spawn_stub_presenter(None);
    let mut session =
        start_virtual_tui_session(tddy_fs_testing::disk_fs(), &*factory, false).expect("session");
    let text: String = (0..10)
        .map(|part| format!("#SEG-{part}:{}", "a".repeat(93)))
        .collect();
    assert_eq!(text.len(), 1_000);

    // When — typed by a task of its own: the terminal takes no more input while nobody reads its output
    let input = session.input_tx.clone();
    let typed = text.clone();
    tokio::spawn(async move {
        input.send(encode_resize(COLS, ROWS)).await.unwrap();
        for byte in typed.bytes() {
            input.send(vec![byte]).await.unwrap();
        }
    });

    // Then
    let mut screen = ScreenParser::new(ROWS, COLS);
    let deadline = Instant::now() + Duration::from_secs(60);
    while !screen.compact_contents().contains(&text) {
        let Ok(frame) = timeout_at(deadline, session.output_rx.recv()).await else {
            panic!(
                "the text is not echoed whole:\n{}",
                screen.contents().trim_end()
            );
        };
        screen.feed(&frame.expect("the terminal ended"));
        while let Ok(frame) = session.output_rx.try_recv() {
            screen.feed(&frame);
        }
    }
    session.shutdown.store(true, Ordering::Relaxed);
    shutdown.store(true, Ordering::Relaxed);
}
