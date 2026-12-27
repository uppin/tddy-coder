//! The process's wasmtime engine survives signals delivered to any of its threads (macOS).
//!
//! wasmtime 36's Mach-port exception handler runs on a thread of its own, and that thread
//! aborts the process when its `mach_msg` receive is interrupted (`MACH_RCV_INTERRUPTED`) — which
//! any signal with a handler installed does when the kernel offers it to that thread. A process
//! that reaps children (tokio's SIGCHLD) gets one as soon as two arrive together. The engines of
//! this crate therefore use signal handlers for guest faults, not Mach ports.
#![cfg(target_os = "macos")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

extern "C" {
    fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
    fn getpid() -> i32;
    fn pthread_sigmask(how: i32, set: *const u32, old: *mut u32) -> i32;
}

const SIGUSR1: i32 = 30;
const SIG_BLOCK: i32 = 1;

static HANDLED: AtomicU64 = AtomicU64::new(0);

/// A handler slow enough that the next signal arrives while it runs: SIGUSR1 is blocked on the
/// thread running it meanwhile, so the kernel offers the next one to another thread.
extern "C" fn on_signal(_: i32) {
    let mut sum = 0u64;
    for i in 0..300_000u64 {
        sum = std::hint::black_box(sum.wrapping_add(i));
    }
    std::hint::black_box(sum);
    HANDLED.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn a_signal_storm_does_not_abort_a_process_holding_the_grammar_engine() {
    // Given the process's engine (creating it starts wasmtime's trap handling)
    let _grammars =
        tddy_zed_extensions::grammar::GrammarStore::new(Arc::new(tddy_fs_testing::DiskFs))
            .expect("a grammar store");
    // and a handler for SIGUSR1, which this thread leaves to the others
    unsafe { signal(SIGUSR1, on_signal) };
    let blocked: u32 = 1 << (SIGUSR1 - 1);
    unsafe { pthread_sigmask(SIG_BLOCK, &blocked, std::ptr::null_mut()) };

    // When the process is sent SIGUSR1 in quick succession
    for _ in 0..3000 {
        unsafe { kill(getpid(), SIGUSR1) };
        std::thread::sleep(std::time::Duration::from_micros(50));
    }

    // Then it is still running and the handler ran
    assert!(
        HANDLED.load(Ordering::Relaxed) > 0,
        "the signals were handled"
    );
}
