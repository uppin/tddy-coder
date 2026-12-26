//! A host binary for the spawn worker's tests, never shipped: it does what `tddy-daemon` and
//! `tddy-desktop` do first thing in `main` — serve as the spawn worker when started as one — so a
//! test can run the worker as a real process and kill it.

fn main() {
    tddy_spawn::spawn_worker::serve_if_worker_invocation();
    eprintln!(
        "spawn_worker_host: a test host for the spawn worker; start it with {}",
        tddy_spawn::spawn_worker::WORKER_MODE_ARG
    );
    std::process::exit(2);
}
