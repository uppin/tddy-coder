//! The worker's loop: read request envelopes from the request pipe and serve each on a thread of its
//! own, writing every line it produces under one write lock on the response pipe, so a slow request
//! never holds up a fast one and no two lines interleave.
//!
//! The forked worker's child and `spawn_worker_over` both run this loop.

use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};

use tddy_git_exec_contract::GitProgram;

use super::wire::{RequestId, WorkerEnvelope, WorkerLine};
use super::{run_spawn, CloneRequest, WorkerEvent, WorkerRequest, WorkerResponse};
use crate::child_exit::ChildExit;
use crate::git_progress::GitProgress;

/// Serve requests until the request pipe closes, then return once every request still running has
/// written its result.
pub(super) fn serve(
    git: GitProgram,
    request_reader: super::PipeEnd,
    response_writer: super::PipeEnd,
) {
    serve_on(git, request_reader, Arc::new(Mutex::new(response_writer)));
}

/// [`serve`], writing to a response pipe something else writes to as well: the worker process's
/// logger ([`super::process`]) writes its records under the same lock, so they never interleave
/// with a request's lines.
pub(super) fn serve_on(
    git: GitProgram,
    request_reader: super::PipeEnd,
    response_writer: Arc<Mutex<super::PipeEnd>>,
) {
    log::info!("spawn_worker: started, waiting for requests");
    let git = &git;
    std::thread::scope(|scope| {
        for line in BufReader::new(request_reader).lines() {
            let line = match line {
                Ok(line) => line,
                Err(e) => {
                    log::error!("spawn_worker: reading the request pipe failed: {}", e);
                    break;
                }
            };
            log::info!("spawn_worker: received request ({} bytes)", line.len());
            let out = &response_writer;
            scope.spawn(move || serve_line(git, &line, out));
        }
    });
}

fn serve_line(git: &GitProgram, line: &str, out: &Arc<Mutex<super::PipeEnd>>) {
    let envelope: WorkerEnvelope = match serde_json::from_str(line) {
        Ok(envelope) => envelope,
        Err(e) => {
            log::error!("spawn_worker: unreadable request: {}", e);
            // Only a line that names its id can be answered: nobody else is waiting on it.
            if let Some(id) = line_id(line) {
                let response = WorkerResponse::Error {
                    message: e.to_string(),
                };
                write_line(out, &WorkerLine::Result { id, response });
            }
            return;
        }
    };
    let id = envelope.id;
    let response = match envelope.request {
        WorkerRequest::Spawn(req) => {
            // The wait thread of the child outlives this request, so its report owns the pipe.
            let pipe = Arc::clone(out);
            run_spawn(
                &req,
                Some(Box::new(move |pid, exit| report_exit(&pipe, id, pid, exit))),
            )
        }
        WorkerRequest::Clone(req) => run_clone(
            git,
            &req,
            |pid| write_event(out, id, WorkerEvent::Started { pid }),
            |progress| write_event(out, id, WorkerEvent::CloneProgress(progress)),
        ),
        WorkerRequest::Signal { pid, signal } => signal_child(pid, signal),
    };
    write_line(out, &WorkerLine::Result { id, response });
}

fn run_clone(
    git: &GitProgram,
    req: &CloneRequest,
    on_started: impl FnOnce(u32),
    on_progress: impl FnMut(GitProgress),
) -> WorkerResponse {
    log::info!(
        "spawn_worker: calling clone_as_user os_user={} dest={}",
        req.os_user,
        req.destination
    );
    let result = req.run(git, on_started, on_progress);
    match &result {
        Ok(()) => log::info!("spawn_worker: clone_as_user ok dest={}", req.destination),
        Err(e) => log::warn!(
            "spawn_worker: clone_as_user err dest={} err={}",
            req.destination,
            e
        ),
    }
    match result {
        Ok(()) => WorkerResponse::CloneOk,
        Err(e) => WorkerResponse::Error {
            message: e.to_string(),
        },
    }
}

/// Send `signal` to `pid`, a child this worker spawned, under the gate its reaper holds: answered
/// [`crate::child_signal::Signalled::ChildEnded`] once the reaper has marked it ended, and an error
/// for a pid this worker never spawned.
fn signal_child(pid: u32, signal: i32) -> WorkerResponse {
    #[cfg(unix)]
    {
        match crate::child_signal::ToolSignal::send_from_worker(pid, signal) {
            Ok(outcome) => WorkerResponse::Signalled { outcome },
            Err(e) => WorkerResponse::Error {
                message: e.to_string(),
            },
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (pid, signal);
        WorkerResponse::Error {
            message: "signalling a child is not supported here".to_string(),
        }
    }
}

/// Report that the child spawned for request `id` ended, from the thread that reaped it.
fn report_exit(out: &Mutex<super::PipeEnd>, id: RequestId, pid: u32, exit: ChildExit) {
    write_event(
        out,
        id,
        WorkerEvent::Exited {
            pid,
            code: exit.code,
            signal: exit.signal,
        },
    );
}

/// Report an event of request `id`, ahead of its result.
fn write_event(out: &Mutex<super::PipeEnd>, id: RequestId, event: WorkerEvent) {
    write_line(out, &WorkerLine::Event { id, event });
}

/// The request id a line carries, when it is JSON with one.
fn line_id(line: &str) -> Option<RequestId> {
    serde_json::from_str::<serde_json::Value>(line)
        .ok()?
        .get("id")?
        .as_u64()
}

/// Write one line and flush it, holding the response pipe's write lock for the whole line.
fn write_line(out: &Mutex<super::PipeEnd>, line: &WorkerLine) {
    // Logged only once the lock is released: in a worker process the logger writes to this pipe.
    if let Err(e) = write_line_quietly(out, line) {
        log::error!("spawn_worker: failed to write a response line: {}", e);
    }
}

/// [`write_line`] without logging a failure — what the worker process's logger writes with, since
/// logging its own failure would call it again.
pub(super) fn write_line_quietly(
    out: &Mutex<super::PipeEnd>,
    line: &WorkerLine,
) -> std::io::Result<()> {
    let json = serde_json::to_string(line).expect("a worker line always serializes");
    let mut writer = out
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    writer
        .write_all(format!("{json}\n").as_bytes())
        .and_then(|()| writer.flush())
}
