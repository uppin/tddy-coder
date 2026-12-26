//! The daemon side of the worker: requests matched to their answers by id, events delivered before
//! results, a worker that died replaced on the next request, and the in-process loop a test drives
//! over pipes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use tddy_git_exec_contract::GitProgram;

use super::process::{LaunchedWorker, WorkerCommand};
use super::wire::{RequestId, WorkerEnvelope, WorkerLine};
use super::{CloneRequest, SpawnRequest, SpawnResult, WorkerEvent, WorkerRequest, WorkerResponse};
use crate::child_exit::{ChildExit, ExitSender};

/// Client for sending spawn requests to the worker. Used by the async daemon. Clones share one
/// worker, and concurrent calls each wait only for their own answer.
///
/// A client that started its worker ([`SpawnClient::start`]) supervises it: when the worker dies it
/// is reaped and how it ended is logged, and the next request starts a new worker and is sent to it.
/// Requests the dead worker had already been sent fail ("abandoned") and are never sent again — a
/// clone or a spawn may have run, and running it twice is worse than reporting it.
#[derive(Clone)]
pub struct SpawnClient {
    shared: Arc<Shared>,
}

struct Shared {
    /// Request ids, unique across every worker this client has had.
    next_id: AtomicU64,
    /// How a dead worker is replaced. `None` for a client over pipes it did not start
    /// ([`client_over`]), whose worker's death fails every later request.
    command: Option<WorkerCommand>,
    /// The worker requests go to now. Replaced, under this lock, when it has died.
    link: Mutex<Arc<Link>>,
}

/// One worker and the pipes to it.
struct Link {
    worker_pid: u32,
    request_tx: Mutex<super::PipeEnd>,
    pending: Arc<Mutex<Pending>>,
}

/// The requests written and not yet answered, by id. When the response pipe closes the reader
/// thread clears the table: dropping each sender wakes its caller, and `open` turns new requests away.
struct Pending {
    open: bool,
    by_id: HashMap<RequestId, mpsc::Sender<WorkerLine>>,
    /// Where the end of the child a spawn request started is reported. Outlives the request's
    /// result: the worker writes [`WorkerEvent::Exited`] for as long as it holds the child.
    exits: HashMap<RequestId, ExitSender>,
    /// How the worker ended, once its process was reaped (`was killed by SIGTERM (signal 15)`).
    ended: Option<String>,
}

/// Reaps a worker process once its response pipe closed.
type Reaper = Box<dyn FnOnce() -> std::io::Result<std::process::ExitStatus> + Send>;

impl SpawnClient {
    /// Start a worker with `command` and supervise it: a worker that dies is replaced on the next
    /// request.
    pub fn start(command: WorkerCommand) -> anyhow::Result<Self> {
        let link = Link::start(&command)?;
        Ok(Self::with_link(link, Some(command)))
    }

    fn with_link(link: Link, command: Option<WorkerCommand>) -> Self {
        Self {
            shared: Arc::new(Shared {
                next_id: AtomicU64::new(1),
                command,
                link: Mutex::new(Arc::new(link)),
            }),
        }
    }

    /// The pid of the worker requests go to now — a new one once a dead worker was replaced.
    #[must_use]
    pub fn worker_pid(&self) -> u32 {
        self.shared.link.lock().unwrap().worker_pid
    }

    /// [`SpawnClient::clone_repo`], with each [`WorkerEvent`] the worker reports for this request
    /// handed to `on_event` as it arrives, before the result.
    pub fn clone_repo_observed(
        &self,
        req: CloneRequest,
        on_event: impl FnMut(WorkerEvent),
    ) -> anyhow::Result<()> {
        match self.request(WorkerRequest::Clone(req), on_event, None)? {
            WorkerResponse::CloneOk => Ok(()),
            WorkerResponse::Error { message } => Err(anyhow::anyhow!("{}", message)),
            WorkerResponse::SpawnOk { .. } => Err(anyhow::anyhow!("unexpected spawn_ok for clone")),
            WorkerResponse::Signalled { .. } => {
                Err(anyhow::anyhow!("unexpected signalled for clone"))
            }
        }
    }

    pub fn spawn(&self, req: SpawnRequest) -> anyhow::Result<SpawnResult> {
        match self.request(WorkerRequest::Spawn(Box::new(req)), |_| {}, None)? {
            WorkerResponse::SpawnOk { result } => Ok(result),
            WorkerResponse::Error { message } => Err(anyhow::anyhow!("{}", message)),
            WorkerResponse::CloneOk => Err(anyhow::anyhow!("unexpected clone_ok for spawn")),
            WorkerResponse::Signalled { .. } => {
                Err(anyhow::anyhow!("unexpected signalled for spawn"))
            }
        }
    }

    /// Ask the worker to send `signal` to `pid`, a child it spawned for this client
    /// ([`WorkerRequest::Signal`]), and wait for its answer. A worker that replaced the one that
    /// spawned `pid` never spawned it, and answers an error.
    pub fn signal_child(
        &self,
        pid: u32,
        signal: i32,
    ) -> anyhow::Result<crate::child_signal::Signalled> {
        match self.request(WorkerRequest::Signal { pid, signal }, |_| {}, None)? {
            WorkerResponse::Signalled { outcome } => Ok(outcome),
            WorkerResponse::Error { message } => Err(anyhow::anyhow!("{}", message)),
            WorkerResponse::SpawnOk { .. } => {
                Err(anyhow::anyhow!("unexpected spawn_ok for signal"))
            }
            WorkerResponse::CloneOk => Err(anyhow::anyhow!("unexpected clone_ok for signal")),
        }
    }

    pub fn clone_repo(&self, req: CloneRequest) -> anyhow::Result<()> {
        self.clone_repo_observed(req, |_| {})
    }

    /// Send one request under a fresh id and wait for its result, handing its events to `on_event`.
    /// `exit`, when given, is resolved by the [`WorkerEvent::Exited`] the worker writes for this
    /// request — after its result, for as long as the child lives.
    pub(crate) fn request(
        &self,
        req: WorkerRequest,
        mut on_event: impl FnMut(WorkerEvent),
        exit: Option<ExitSender>,
    ) -> anyhow::Result<WorkerResponse> {
        let label = worker_request_label(&req);
        let started = Instant::now();
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);
        let envelope = serde_json::to_string(&WorkerEnvelope { id, request: req })?;
        let (link, answers_rx) = self.send(id, &label, &envelope, exit)?;
        log::info!(
            "SpawnClient: waiting for worker pid={} {} id={}",
            link.worker_pid,
            label,
            id
        );
        loop {
            match answers_rx.recv() {
                Ok(WorkerLine::Event { event, .. }) => on_event(event),
                Ok(WorkerLine::Result { response, .. }) => {
                    log::info!(
                        "SpawnClient: received result elapsed_ms={} {}",
                        started.elapsed().as_millis(),
                        label
                    );
                    return Ok(response);
                }
                // Log lines are relayed by the reader thread and never routed to a request.
                Ok(WorkerLine::Log { .. }) => {}
                Err(mpsc::RecvError) => anyhow::bail!(
                    "spawn worker pid={} exited; request {} abandoned after {:?}",
                    link.worker_pid,
                    id,
                    started.elapsed()
                ),
            }
        }
    }

    /// Write request `id` to a live worker and answer the worker and the channel its lines arrive on.
    ///
    /// A worker found dead is replaced first. A write refused with a broken pipe means the worker
    /// died before the reader thread saw its pipe close: nothing of the request reached it, so it is
    /// written once more, to a new worker.
    fn send(
        &self,
        id: RequestId,
        label: &str,
        envelope: &str,
        mut exit: Option<ExitSender>,
    ) -> anyhow::Result<(Arc<Link>, mpsc::Receiver<WorkerLine>)> {
        let mut retried = false;
        loop {
            let link = self.live_link(id)?;
            let (answers_tx, answers_rx) = mpsc::channel();
            // Registered before the write, so the answer cannot arrive before its route exists.
            link.register(id, answers_tx, exit.take())?;
            log::info!(
                "SpawnClient: sending to worker pid={} {} id={}",
                link.worker_pid,
                label,
                id
            );
            let error = match link.write_envelope(envelope) {
                Ok(()) => return Ok((link, answers_rx)),
                Err(error) => error,
            };
            exit = link.unregister(id);
            let worker_gone = error.kind() == std::io::ErrorKind::BrokenPipe;
            if worker_gone && !retried && self.shared.command.is_some() {
                link.close();
                retried = true;
                continue;
            }
            anyhow::bail!(
                "spawn worker pid={} request pipe: {}",
                link.worker_pid,
                error
            );
        }
    }

    /// The worker to send request `id` to: the current one while it lives, else — for a client that
    /// started its worker — a new one, started now. A client over pipes it did not start fails.
    fn live_link(&self, id: RequestId) -> anyhow::Result<Arc<Link>> {
        let mut current = self.shared.link.lock().unwrap();
        let Some(command) = self.shared.command.as_ref() else {
            return current.open_or_not_sent(id).map(|()| Arc::clone(&current));
        };
        if current.open_or_not_sent(id).is_ok() {
            return Ok(Arc::clone(&current));
        }
        let gone = current.not_sent(id);
        log::warn!("SpawnClient: {gone}; starting a new spawn worker");
        let replacement = Link::start(command)
            .map_err(|e| anyhow::anyhow!("{gone}; starting a new spawn worker failed: {e:#}"))?;
        log::info!(
            "SpawnClient: spawn worker pid={} replaces pid={}",
            replacement.worker_pid,
            current.worker_pid
        );
        *current = Arc::new(replacement);
        Ok(Arc::clone(&current))
    }
}

impl Link {
    /// Start a worker process with `command` and route its lines.
    fn start(command: &WorkerCommand) -> anyhow::Result<Self> {
        let LaunchedWorker {
            pid,
            request_writer,
            response_reader,
            mut child,
        } = command.launch()?;
        log::info!(
            "SpawnClient: started spawn worker pid={} ({})",
            pid,
            command.program().display()
        );
        let reaper: Reaper = Box::new(move || child.wait());
        Ok(Self::over(
            request_writer,
            response_reader,
            pid,
            Some(reaper),
        ))
    }

    /// A link over pipes to the worker `worker_pid`, whose lines a new reader thread routes. `reaper`,
    /// when given, reaps the worker once its response pipe closes.
    fn over(
        request_writer: super::PipeEnd,
        response_reader: super::PipeEnd,
        worker_pid: u32,
        reaper: Option<Reaper>,
    ) -> Self {
        let pending = Arc::new(Mutex::new(Pending {
            open: true,
            by_id: HashMap::new(),
            exits: HashMap::new(),
            ended: None,
        }));
        let routed = Arc::clone(&pending);
        std::thread::spawn(move || route_worker_lines(response_reader, routed, worker_pid, reaper));
        Self {
            worker_pid,
            request_tx: Mutex::new(request_writer),
            pending,
        }
    }

    /// `Ok` while the worker can be sent request `id`, else the error that says it was not.
    fn open_or_not_sent(&self, id: RequestId) -> anyhow::Result<()> {
        if self.pending.lock().unwrap().open {
            Ok(())
        } else {
            anyhow::bail!("{}", self.not_sent(id))
        }
    }

    /// `spawn worker pid=N exited (was killed by SIGTERM (signal 15)); request ID not sent`.
    fn not_sent(&self, id: RequestId) -> String {
        match self.pending.lock().unwrap().ended.as_deref() {
            Some(ended) => format!(
                "spawn worker pid={} exited ({ended}); request {id} not sent",
                self.worker_pid
            ),
            None => format!(
                "spawn worker pid={} exited; request {id} not sent",
                self.worker_pid
            ),
        }
    }

    /// Route request `id`'s lines to `answers`, and the end of its child to `exit`.
    fn register(
        &self,
        id: RequestId,
        answers: mpsc::Sender<WorkerLine>,
        exit: Option<ExitSender>,
    ) -> anyhow::Result<()> {
        let mut pending = self.pending.lock().unwrap();
        if !pending.open {
            drop(pending);
            anyhow::bail!("{}", self.not_sent(id));
        }
        pending.by_id.insert(id, answers);
        if let Some(exit) = exit {
            pending.exits.insert(id, exit);
        }
        Ok(())
    }

    /// Forget request `id`, which was not sent, handing back where its child's end was to go.
    fn unregister(&self, id: RequestId) -> Option<ExitSender> {
        let mut pending = self.pending.lock().unwrap();
        pending.by_id.remove(&id);
        pending.exits.remove(&id)
    }

    /// Turn new requests away: the worker is gone, though its reader thread may not have seen it yet.
    fn close(&self) {
        self.pending.lock().unwrap().open = false;
    }

    fn write_envelope(&self, envelope: &str) -> std::io::Result<()> {
        let mut tx = self.request_tx.lock().unwrap();
        tx.write_all(format!("{envelope}\n").as_bytes())
            .and_then(|()| tx.flush())
    }
}

fn worker_request_label(req: &WorkerRequest) -> String {
    match req {
        WorkerRequest::Spawn(s) => format!(
            "op=spawn session={} repo={}",
            s.resume_session_id
                .as_deref()
                .or(s.new_session_id.as_deref())
                .unwrap_or("new"),
            s.repo_path
        ),
        WorkerRequest::Clone(c) => format!("op=clone dest={} os_user={}", c.destination, c.os_user),
        WorkerRequest::Signal { pid, signal } => format!("op=signal pid={pid} signal={signal}"),
    }
}

/// Route every line the worker writes to the request it answers, and log each record the worker
/// logged. The response pipe closing, or a line that does not decode, ends the routing: the table is
/// cleared, so every waiting caller fails naming the worker's pid. A worker process is then reaped,
/// and how it ended is logged as an error — it is what the next request's error, or its replacement,
/// is explained by.
#[cfg(unix)]
fn route_worker_lines(
    response_reader: super::PipeEnd,
    pending: Arc<Mutex<Pending>>,
    worker_pid: u32,
    reaper: Option<Reaper>,
) {
    for line in BufReader::new(response_reader).lines() {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                log::error!(
                    "SpawnClient: reading from spawn worker pid={} failed: {}",
                    worker_pid,
                    e
                );
                break;
            }
        };
        match serde_json::from_str::<WorkerLine>(line.trim()) {
            Ok(WorkerLine::Log {
                level,
                target,
                message,
            }) => log::log!(
                target: target.as_str(),
                log::Level::from(level),
                "[spawn worker pid={worker_pid}] {message}"
            ),
            Ok(routed) => deliver(&pending, routed),
            Err(e) => {
                let preview: String = line.chars().take(256).collect();
                log::error!(
                    "SpawnClient: invalid line from spawn worker pid={}: {} (preview: {:?})",
                    worker_pid,
                    e,
                    preview
                );
                break;
            }
        }
    }
    {
        let mut pending = pending.lock().unwrap();
        pending.open = false;
        pending.by_id.clear();
        pending.exits.clear();
    }
    let Some(reap) = reaper else {
        log::info!(
            "SpawnClient: spawn worker pid={} closed its response pipe",
            worker_pid
        );
        return;
    };
    let status = reap();
    // A worker exits cleanly only once its request pipe closed: this client let it go.
    let let_go = matches!(&status, Ok(status) if status.success());
    let ended = super::process::describe_end(status);
    pending.lock().unwrap().ended = Some(ended.clone());
    if let_go {
        log::info!("SpawnClient: spawn worker pid={worker_pid} {ended}");
    } else {
        log::error!(
            "SpawnClient: spawn worker pid={worker_pid} {ended}; the next request starts a new one"
        );
    }
}

/// Hand one line to the caller waiting on its id. A result is the last line for its id, except for
/// the [`WorkerEvent::Exited`] of a spawned child, which resolves the exit its spawn registered.
#[cfg(unix)]
fn deliver(pending: &Mutex<Pending>, line: WorkerLine) {
    let mut pending = pending.lock().unwrap();
    let (id, is_result) = match &line {
        WorkerLine::Event {
            id,
            event: WorkerEvent::Exited { pid, code, signal },
        } => {
            match pending.exits.remove(id) {
                Some(exit) => exit.send(ChildExit {
                    code: *code,
                    signal: *signal,
                }),
                // A plain spawn does not wait on its child's end.
                None => log::debug!(
                    "SpawnClient: nobody waits on the end of pid={} of request id={}",
                    pid,
                    id
                ),
            }
            return;
        }
        WorkerLine::Event { id, .. } => (*id, false),
        WorkerLine::Result { id, response } => {
            if !matches!(response, WorkerResponse::SpawnOk { .. }) {
                // A request that started no child has no end to report.
                pending.exits.remove(id);
            }
            (*id, true)
        }
        // Relayed by the reader thread before it gets here; a log line answers no request.
        WorkerLine::Log { .. } => return,
    };
    let Some(answers) = pending.by_id.get(&id) else {
        log::warn!(
            "SpawnClient: dropping a line for request id={} that is not pending",
            id
        );
        return;
    };
    // A caller that has stopped waiting has nothing left to deliver to.
    let _ = answers.send(line);
    if is_result {
        pending.by_id.remove(&id);
    }
}

/// Serve worker requests read from `request_reader`, writing lines to `response_writer`, on a
/// thread of this process — the worker loop without the fork, so a test can drive it over pipes.
#[cfg(unix)]
pub fn spawn_worker_over(
    git: GitProgram,
    request_reader: super::PipeEnd,
    response_writer: super::PipeEnd,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || super::serve::serve(git, request_reader, response_writer))
}

/// A [`SpawnClient`] over an existing pair of pipe ends, talking to the worker whose pid is
/// `worker_pid` (named in errors when it goes away). It did not start that worker, so it cannot
/// replace it: once the worker is gone, every request fails.
#[cfg(unix)]
pub fn client_over(
    request_writer: super::PipeEnd,
    response_reader: super::PipeEnd,
    worker_pid: u32,
) -> SpawnClient {
    SpawnClient::with_link(
        Link::over(request_writer, response_reader, worker_pid, None),
        None,
    )
}
