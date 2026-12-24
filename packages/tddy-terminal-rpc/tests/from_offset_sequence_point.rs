//! Acceptance: a `FROM_OFFSET` open is a sequence point between the replay it sends and the live
//! output that follows it.
//!
//! A reconnecting client is caught up from its offset to the capture's tip and then handed live
//! output. If the live subscription is taken after the catch-up read, whatever the terminal writes
//! in between is in neither — a hole in the client's terminal that no later byte repairs. The race
//! shows only under concurrent output, so each run opens the stream while a producer that never
//! pauses is writing, and the run is repeated.

mod support;

use std::time::Duration;

use tddy_terminal_rpc::serve_stream_terminal_output_with;
use tokio::time::timeout;

use support::{req_from_offset, StubStore, StubTerminal};

/// Chunks the producer writes: fewer than the broadcast's capacity below, so a lagging receiver
/// cannot be what the test measures, and under the capture ring's 64 KiB, so the ring never
/// evicts the start of the stream the client asks to be caught up from.
const CHUNKS: usize = 9_000;
const RUNS: usize = 100;
const BROADCAST_CAPACITY: usize = 16_384;
const FRAME_BYTES: usize = 8192;
const A_FRAME_ARRIVES_WITHIN: Duration = Duration::from_secs(5);

/// The bytes the producer writes, numbered so a gap or a repeat is visible in a failure message.
fn chunk(n: usize) -> Vec<u8> {
    format!("<{n:05}>").into_bytes()
}

fn everything_the_producer_writes() -> Vec<u8> {
    (0..CHUNKS).flat_map(chunk).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_from_offset_open_neither_loses_nor_repeats_a_byte_written_while_it_opens() {
    let everything = everything_the_producer_writes();
    let mut opened_mid_stream = 0;

    for run in 0..RUNS {
        // Given a terminal whose application writes without pause
        let terminal = StubTerminal::sized_with_broadcast_capacity(24, 80, BROADCAST_CAPACITY);
        let (store, handle) = StubStore::with(terminal);
        let producer = {
            let handle = std::sync::Arc::clone(&handle);
            std::thread::spawn(move || {
                for n in 0..CHUNKS {
                    handle.write(&chunk(n));
                }
            })
        };
        while handle.capture.lock().unwrap().end_offset() < (everything.len() / 8) as u64 {
            std::thread::yield_now();
        }

        // When a client opens FROM_OFFSET 0 while the output is under way
        let mut frames =
            serve_stream_terminal_output_with(&store, req_from_offset("s1", "", 0), FRAME_BYTES)
                .await
                .expect("stream opened");
        if handle.capture.lock().unwrap().end_offset() < everything.len() as u64 {
            opened_mid_stream += 1;
        }

        // Then the bytes it receives are exactly the output, in order, none missing, none twice
        let mut received = Vec::new();
        let (mut replay_bytes, mut replay_end) = (0usize, 0u64);
        while received.len() < everything.len() {
            let frame = timeout(A_FRAME_ARRIVES_WITHIN, frames.recv())
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "run {run}: received {} of {} bytes (replay {replay_bytes} ending at \
                         {replay_end}), then nothing: a byte fell between the replay and the \
                         live stream",
                        received.len(),
                        everything.len()
                    )
                })
                .expect("the stream stays open")
                .expect("no error frame");
            if frame.end_offset > 0 {
                replay_bytes += frame.data.len();
                replay_end = frame.end_offset;
            }
            received.extend_from_slice(&frame.data);
        }
        producer.join().expect("the producer finished");
        assert_eq!(
            String::from_utf8_lossy(&received),
            String::from_utf8_lossy(&everything),
            "run {run}"
        );
    }

    // A run that opened after the producer finished proves nothing about the race.
    assert!(
        opened_mid_stream > 0,
        "no run opened its stream while output was still being written"
    );
}
