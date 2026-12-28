//! Transport-agnostic streaming bridge for [`TerminalSessionService`].
//!
//! These functions consolidate the resize / capture-replay / broadcast-subscribe / ACK-framing
//! logic that was previously duplicated between `tddy-daemon`'s gRPC `ConnectionService` and
//! `tddy-coder`'s LiveKit `SessionConnectionServiceRpc`. Both backends now delegate here behind a
//! [`TerminalSessionStore`] impl.
//!
//! Replay model: [`serve_stream_terminal_output`] sends the mode prologue and the current last
//! frame (a tail chunk of the capture ring, tagged with its absolute byte offsets) as the first
//! frames, then bridges live broadcast output until the child exits. Older history is fetched on
//! demand via [`serve_get_terminal_history`] as the user scrolls up.
//!
//! Frame identity: every frame a stream emits — prologue, replay/catch-up, ACK and live tail —
//! carries the session id and the RESOLVED terminal id it came from, so a client can drop output
//! belonging to another terminal instead of painting it into the wrong one.

use std::future::Future;
use std::sync::{Arc, Weak};

use bytes::Bytes;
use tddy_rpc::Status;
use tddy_task_terminal::{CaptureChunk, ScreenSnapshot};
use tokio::sync::{mpsc, Notify};
use tokio_stream::Stream;

use crate::proto::terminal_session::{
    GetTerminalHistoryRequest, SessionTerminalInput, SessionTerminalOutput, StreamReplayMode,
    StreamTerminalOutputRequest, TerminalHistoryChunk,
};
use crate::session::{TerminalSession, TerminalSessionStore};

/// Default size of the "current last frame" sent on reconnect — roughly a few screens of output,
/// large enough to show the user what is on screen now without dumping the whole ring.
pub const DEFAULT_INITIAL_FRAME_BYTES: usize = 8 * 1024;

/// The default has to be a real budget, and it is the one every transport that does not pick its
/// own opens with. Zero would make every open emit an empty anchor and replay nothing, so a
/// reconnecting client would repaint from a blank screen; a megabyte or more would make the first
/// frame of a long-lived terminal exceed a transport's per-message limit, which is the regression
/// the per-frame chunking exists to prevent. Checked at compile time because a default nobody
/// passes has no test that would notice.
const _: () = assert!(
    DEFAULT_INITIAL_FRAME_BYTES > 0 && DEFAULT_INITIAL_FRAME_BYTES < 1024 * 1024,
    "the default initial frame budget must be a nonzero fraction of a transport message"
);

/// Why a chunk presented without the lease is refused — the same words the unary
/// `SendTerminalInput` refusal uses.
const INPUT_REFUSED: &str = "terminal controlled by another screen";

/// Capacity of the mpsc channel bridging broadcast output to the RPC stream.
pub const TERMINAL_OUTPUT_CHANNEL_CAPACITY: usize = 64;

/// The reserved terminal id for a session's original (agent) terminal; an empty `terminal_id`
/// in a request resolves to this.
pub const MAIN_TERMINAL_ID: &str = "main";

/// Resolve an empty `terminal_id` to the reserved main terminal id.
pub fn resolved_terminal_id(terminal_id: &str) -> &str {
    if terminal_id.is_empty() {
        MAIN_TERMINAL_ID
    } else {
        terminal_id
    }
}

/// The session and terminal a stream's frames belong to. Every frame a stream emits carries it, so
/// a client can tell its own terminal's bytes from another terminal's and drop what is not its own
/// instead of silently painting it. Frames are only ever built through this type, so no frame can
/// leave the bridge unidentified.
#[derive(Clone)]
struct FrameIdentity {
    session_id: String,
    /// Always the RESOLVED terminal id — see [`resolved_terminal_id`].
    terminal_id: String,
}

impl FrameIdentity {
    fn new(session_id: &str, terminal_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            terminal_id: resolved_terminal_id(terminal_id).to_string(),
        }
    }

    /// A data frame carrying terminal output bytes. `start_offset` / `end_offset` / `at_oldest` are
    /// populated only on the initial replay frame; live tail frames leave them at their zero
    /// defaults.
    fn data_frame(&self, data: Vec<u8>) -> SessionTerminalOutput {
        SessionTerminalOutput {
            data,
            acked_input_offset: 0,
            start_offset: 0,
            end_offset: 0,
            at_oldest: false,
            session_id: self.session_id.clone(),
            terminal_id: self.terminal_id.clone(),
            snapshot: false,
            snapshot_rows: 0,
            snapshot_cols: 0,
            refused_input_offset: 0,
            input_refusal: String::new(),
        }
    }

    /// The initial replay frame: the current last frame, tagged with its absolute offsets and
    /// whether it reaches the ring's oldest retained byte (so the client knows whether older
    /// history exists).
    fn initial_replay_frame(
        &self,
        data: Vec<u8>,
        start_offset: u64,
        end_offset: u64,
        at_oldest: bool,
    ) -> SessionTerminalOutput {
        SessionTerminalOutput {
            data,
            acked_input_offset: 0,
            start_offset,
            end_offset,
            at_oldest,
            session_id: self.session_id.clone(),
            terminal_id: self.terminal_id.clone(),
            snapshot: false,
            snapshot_rows: 0,
            snapshot_cols: 0,
            refused_input_offset: 0,
            input_refusal: String::new(),
        }
    }

    /// The snapshot frame of a `SNAPSHOT` open: the repaint, spanning `[0, snapshot.offset)` of the
    /// output stream, with the grid it was serialized at.
    fn snapshot_frame(&self, snapshot: ScreenSnapshot) -> SessionTerminalOutput {
        SessionTerminalOutput {
            data: snapshot.data,
            end_offset: snapshot.offset,
            snapshot: true,
            snapshot_rows: u32::from(snapshot.rows),
            snapshot_cols: u32::from(snapshot.cols),
            ..self.data_frame(Vec::new())
        }
    }

    /// A refusal frame: the input chunk ending at cumulative `refused_input_offset` was dropped and
    /// never reached the PTY, for `reason`. Carries no data; the stream stays open.
    fn refusal_frame(&self, refused_input_offset: u64, reason: &str) -> SessionTerminalOutput {
        SessionTerminalOutput {
            refused_input_offset,
            input_refusal: reason.to_string(),
            ..self.data_frame(Vec::new())
        }
    }

    /// An ACK frame: empty `data` carrying the applied input offset.
    fn ack_frame(&self, acked_input_offset: u64) -> SessionTerminalOutput {
        SessionTerminalOutput {
            data: Vec::new(),
            acked_input_offset,
            start_offset: 0,
            end_offset: 0,
            at_oldest: false,
            session_id: self.session_id.clone(),
            terminal_id: self.terminal_id.clone(),
            snapshot: false,
            snapshot_rows: 0,
            snapshot_cols: 0,
            refused_input_offset: 0,
            input_refusal: String::new(),
        }
    }
}

/// What an opening client asks the stream to replay: which replay mode, where to resume from, and
/// the terminal dimensions to resize the PTY to. Carried by both the split
/// (`StreamTerminalOutput`) and the bidi (`StreamSessionTerminalIO`) open messages.
struct OpenSelection {
    mode: StreamReplayMode,
    from_offset: u64,
    initial_cols: u32,
    initial_rows: u32,
    /// Where the bidi input half signals "send a fresh snapshot". `None` on the split output
    /// stream, which has no input half to ask.
    resync: Option<Arc<Notify>>,
}

/// Serve `StreamTerminalOutput`: the mode prologue + current last frame first, then live broadcast
/// output (interleaved with input-offset ACKs) until the child exits.
///
/// Returns the mpsc receiver the caller drains into its transport's server stream, or a [`Status`]
/// when the session or terminal cannot be resolved.
pub async fn serve_stream_terminal_output(
    store: &dyn TerminalSessionStore,
    req: StreamTerminalOutputRequest,
) -> Result<mpsc::Receiver<Result<SessionTerminalOutput, Status>>, Status> {
    serve_stream_terminal_output_with(store, req, DEFAULT_INITIAL_FRAME_BYTES).await
}

/// Same as [`serve_stream_terminal_output`] with an explicit initial-frame byte budget. Used by
/// tests to exercise the chunking with a small ring.
pub async fn serve_stream_terminal_output_with(
    store: &dyn TerminalSessionStore,
    req: StreamTerminalOutputRequest,
    initial_frame_bytes: usize,
) -> Result<mpsc::Receiver<Result<SessionTerminalOutput, Status>>, Status> {
    let terminal_id = resolved_terminal_id(&req.terminal_id).to_string();
    let session = store
        .get_terminal(&req.session_id, &terminal_id)
        .await
        .ok_or_else(|| Status::not_found("terminal not found or not running"))?;

    let (tx, rx) = mpsc::channel(TERMINAL_OUTPUT_CHANNEL_CAPACITY);
    open_replay_ack_live(
        session,
        tx,
        FrameIdentity::new(&req.session_id, &terminal_id),
        OpenSelection {
            mode: replay_mode_from_i32(req.mode),
            from_offset: req.from_offset,
            initial_cols: req.initial_cols,
            initial_rows: req.initial_rows,
            resync: None,
        },
        initial_frame_bytes,
    )
    .await?;
    Ok(rx)
}

/// Shared open / replay / catch-up / ack / live sequence used by BOTH the split
/// (`StreamTerminalOutput`) and the bidi (`StreamSessionTerminalIO`) variants.
///
/// Sends the mode prologue first, then:
/// - [`StreamReplayMode::Tail`] (first connect): the current last-frame tail chunk (tagged with its
///   absolute offsets), resizes the PTY to the client's dimensions and drains the pre-resize
///   broadcast so the bridge only forwards the fresh post-resize frame.
/// - [`StreamReplayMode::FromOffset`] (reconnect): chunked catch-up via `replay_from(from_offset,
///   tip, initial_frame_bytes)` looped until `at_end`, so a terminal that already holds state up
///   to `from_offset` receives only the bytes it missed — no tail chunk, no resize/drain. Exactly
///   one offset-anchored frame is always emitted, even when there is no gap (an empty frame tagged
///   with the capture tip), so every open re-anchors the client's cumulative offset.
///
/// Then emits the current applied-input offset up front (so a stream opening after some input was
/// already applied learns the ACK position immediately), and spawns the live broadcast bridge that
/// forwards stdout bytes interleaved with ACK frames until the child exits.
async fn open_replay_ack_live(
    session: Arc<dyn TerminalSession>,
    tx: mpsc::Sender<Result<SessionTerminalOutput, Status>>,
    identity: FrameIdentity,
    open: OpenSelection,
    initial_frame_bytes: usize,
) -> Result<(), Status> {
    if matches!(open.mode, StreamReplayMode::Snapshot) {
        return open_snapshot(session, tx, identity, open).await;
    }
    let OpenSelection {
        mode,
        from_offset,
        initial_cols,
        initial_rows,
        resync: _,
    } = open;
    // Re-issue the mouse-tracking modes the application enabled as the very first frame, before any
    // replay: a client's VT only reports clicks/drags/scrolls once it has seen the DECSET, and the
    // capture ring may have trimmed past the startup bytes that enabled them.
    let prologue = session
        .capture()
        .lock()
        .map(|cap| cap.mode_prologue())
        .unwrap_or_default();
    if !prologue.is_empty() {
        let _ = tx.send(Ok(identity.data_frame(prologue))).await;
    }

    let empty_chunk = || CaptureChunk {
        data: Vec::new(),
        start_offset: 0,
        end_offset: 0,
        at_oldest: true,
        at_end: true,
    };

    match mode {
        StreamReplayMode::Tail => {
            // The current last frame: a tail chunk of the ring, tagged with its absolute offsets so
            // the client can anchor scroll-up history requests at `start_offset`.
            let last_frame = session
                .capture()
                .lock()
                .map(|cap| cap.replay_last(initial_frame_bytes))
                .unwrap_or_else(|_| empty_chunk());
            if !last_frame.data.is_empty() || last_frame.at_oldest {
                let _ = tx
                    .send(Ok(identity.initial_replay_frame(
                        last_frame.data,
                        last_frame.start_offset,
                        last_frame.end_offset,
                        last_frame.at_oldest,
                    )))
                    .await;
            }

            // Resize the PTY to the client's dimensions before bridging live output so the shell
            // redraws at the browser's actual width. Drain any pre-resize broadcast so the bridge
            // only forwards the fresh post-resize frame.
            //
            // Both are skipped for a terminal with no PTY master to resize: there is no pre-resize
            // output to discard there, so draining would only throw away live bytes the replay
            // chunk above does not cover.
            let resizing = initial_cols > 0 && initial_rows > 0 && session.resizable();
            if resizing {
                session
                    .resize(
                        req_initial_rows_as_u16(initial_rows),
                        req_initial_cols_as_u16(initial_cols),
                    )
                    .await;
                session.trigger_redraw();
            }
            let mut stdout_rx = session.subscribe_stdout();
            if resizing {
                use tokio::sync::broadcast::error::TryRecvError;
                loop {
                    match stdout_rx.try_recv() {
                        Ok(_) => {}
                        Err(TryRecvError::Lagged(_)) => continue,
                        Err(TryRecvError::Empty) | Err(TryRecvError::Closed) => break,
                    }
                }
            }
            spawn_live_bridge(session, tx, identity, LiveOutput::tail(stdout_rx), None);
        }
        StreamReplayMode::FromOffset => {
            // Chunked catch-up: forward-fill from `from_offset` (clamped up to the ring's
            // `start_offset` when older bytes were evicted) to the capture tip, one bounded frame
            // at a time so an oversized retained history never exceeds the transport's per-message
            // limit. Each frame is tagged with its absolute offsets so the client advances its
            // `currentOffset` to the tip; `at_oldest` signals older history was evicted.
            //
            // `from_offset` is clamped DOWN to the tip as well: a client whose cumulative counter
            // drifted ahead of the stream would otherwise be handed its own bogus offset back, and
            // would keep asking for bytes the capture will never hold — replaying nothing for the
            // rest of the session.
            // The tip and the live subscription are taken under the capture lock every producer
            // holds while it appends and broadcasts, so the live stream starts exactly at the tip:
            // a byte written while the catch-up below runs is in the receiver, not in a hole
            // between the replay and a later subscription.
            let (tip, stdout_rx) = {
                let capture = session.capture();
                let held = capture.lock();
                let subscribed = session.subscribe_stdout();
                (
                    held.map(|cap| cap.end_offset()).unwrap_or_default(),
                    subscribed,
                )
            };
            let mut cursor = from_offset.min(tip);
            // Every open emits exactly one offset-anchored frame before any live byte, so the open
            // SETS the client's cumulative offset instead of leaving it to be inferred from frames
            // that carry none (the mode prologue above, live tail frames below). When the catch-up
            // found no gap the anchor is the empty chunk itself, tagged with the tip.
            let mut anchored = false;
            loop {
                let chunk = session
                    .capture()
                    .lock()
                    .map(|cap| cap.replay_from(cursor, tip, initial_frame_bytes))
                    .unwrap_or_else(|_| empty_chunk());
                let (end_offset, at_end) = (chunk.end_offset, chunk.at_end);
                if !chunk.data.is_empty() || !anchored {
                    let _ = tx
                        .send(Ok(identity.initial_replay_frame(
                            chunk.data,
                            chunk.start_offset,
                            chunk.end_offset,
                            chunk.at_oldest,
                        )))
                        .await;
                    anchored = true;
                }
                cursor = end_offset;
                if at_end {
                    break;
                }
            }
            // No tail chunk, no resize/drain on reconnect — the terminal already holds the right
            // dimensions and state up to `from_offset`; we only fill the gap then go live.
            spawn_live_bridge(session, tx, identity, LiveOutput::tail(stdout_rx), None);
        }
        // Handled before the prologue, by `open_snapshot`.
        StreamReplayMode::Snapshot => unreachable!("a snapshot open returns above"),
    }
    Ok(())
}

/// The `SNAPSHOT` open: the screen as it is now, then only what is written after it.
///
/// Refused with `FAILED_PRECONDITION` — before anything is streamed — while the terminal's screen
/// model does not know the PTY's size. Otherwise the open resizes first when it asks for a grid
/// the terminal does not have (an opener without the control lease arrives with its grid zeroed,
/// see `service.rs`), applying it to the PTY and the model, so the snapshot is taken at the
/// client's grid. There is no mode prologue, no raw replay and no redraw signal: the snapshot
/// carries the modes, and the application is never nudged.
async fn open_snapshot(
    session: Arc<dyn TerminalSession>,
    tx: mpsc::Sender<Result<SessionTerminalOutput, Status>>,
    identity: FrameIdentity,
    open: OpenSelection,
) -> Result<(), Status> {
    let grid = session.capture().lock().ok().and_then(|cap| cap.grid());
    let Some(grid) = grid else {
        return Err(crate::session::unsized_screen_refusal());
    };
    let wanted = (
        req_initial_rows_as_u16(open.initial_rows),
        req_initial_cols_as_u16(open.initial_cols),
    );
    let asks_for_grid = open.initial_rows > 0 && open.initial_cols > 0;
    if asks_for_grid && session.resizable() && wanted != grid {
        session.resize(wanted.0, wanted.1).await;
    }
    let (snapshot, live) = session.snapshot_and_subscribe()?;
    let offset = snapshot.offset;
    let _ = tx.send(Ok(identity.snapshot_frame(snapshot))).await;
    spawn_live_bridge(
        session,
        tx,
        identity,
        LiveOutput::stamped(live, offset),
        open.resync,
    );
    Ok(())
}

/// The live half of an output stream: the broadcast receiver and, on a `SNAPSHOT` stream, the
/// absolute offset the next byte sits at. A stamped stream can be resynced; an unstamped one
/// (`TAIL` / `FROM_OFFSET`) carries no offsets and keeps its byte semantics.
struct LiveOutput {
    rx: tokio::sync::broadcast::Receiver<Bytes>,
    /// Where the next live byte sits, when the stream stamps offsets.
    next_offset: Option<u64>,
}

impl LiveOutput {
    fn tail(rx: tokio::sync::broadcast::Receiver<Bytes>) -> Self {
        Self {
            rx,
            next_offset: None,
        }
    }

    fn stamped(rx: tokio::sync::broadcast::Receiver<Bytes>, from_offset: u64) -> Self {
        Self {
            rx,
            next_offset: Some(from_offset),
        }
    }

    /// Whether this stream can be resynced: only a stamped (`SNAPSHOT`) one has a snapshot to send.
    fn resyncable(&self) -> bool {
        self.next_offset.is_some()
    }

    /// A live data frame, stamped with the offsets it occupies when the stream stamps.
    fn data_frame(&mut self, identity: &FrameIdentity, bytes: &Bytes) -> SessionTerminalOutput {
        let mut frame = identity.data_frame(bytes.to_vec());
        if let Some(start) = self.next_offset {
            let end = start + bytes.len() as u64;
            frame.start_offset = start;
            frame.end_offset = end;
            self.next_offset = Some(end);
        }
        frame
    }

    /// Re-take the snapshot: the returned frame is the screen at a new sequence point, the
    /// receiver is replaced (whatever the old one had queued is covered by the snapshot and is
    /// dropped with it) and stamping restarts from the snapshot's offset.
    fn resync(
        &mut self,
        session: &dyn TerminalSession,
        identity: &FrameIdentity,
    ) -> Result<SessionTerminalOutput, Status> {
        let (snapshot, live) = session.snapshot_and_subscribe()?;
        self.next_offset = Some(snapshot.offset);
        self.rx = live;
        Ok(identity.snapshot_frame(snapshot))
    }
}

/// Resolves when the bidi input half asks for a fresh snapshot; never, on a stream with no such
/// half. Requests made while the bridge is busy are kept (and coalesced) until it looks again.
async fn resync_requested(resync: &Option<Arc<Notify>>) {
    match resync {
        Some(requested) => requested.notified().await,
        None => std::future::pending().await,
    }
}

/// Spawn the live broadcast bridge: forward stdout bytes interleaved with input-offset ACK frames
/// until the child exits. The current applied offset is emitted up front (before any live byte) so
/// a stream opening after some input was already applied learns the ACK position immediately.
///
/// On a stamped (`SNAPSHOT`) stream every data frame carries its contiguous
/// `[start_offset, end_offset)`, and a lagged receiver or a `resync` request is answered with a
/// fresh snapshot frame instead of a hole. Otherwise live frames carry no offsets and a lag just
/// skips the dropped bytes.
fn spawn_live_bridge(
    session: Arc<dyn TerminalSession>,
    tx: mpsc::Sender<Result<SessionTerminalOutput, Status>>,
    identity: FrameIdentity,
    mut live: LiveOutput,
    resync: Option<Arc<Notify>>,
) {
    let mut acked_rx = session.subscribe_acked_offset();
    let initial_acked = *acked_rx.borrow_and_update();
    let mut pty_done = session.subscribe_pty_done();
    // Weak: the task must not keep the session — and with it the output broadcast — alive, or a
    // stream on a terminal that died would never see `Closed`. A resync upgrades it for the moment.
    let session = Arc::downgrade(&session);
    let bridge_tx = tx.clone();
    tokio::spawn(async move {
        if initial_acked > 0
            && bridge_tx
                .send(Ok(identity.ack_frame(initial_acked)))
                .await
                .is_err()
        {
            return;
        }
        use tokio::sync::broadcast::error::RecvError;
        let mut ack_open = true;
        loop {
            tokio::select! {
                result = live.rx.recv() => match result {
                    Ok(bytes) => {
                        let frame = live.data_frame(&identity, &bytes);
                        if bridge_tx.send(Ok(frame)).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) if live.resyncable() => {
                        if !send_resync(&session, &identity, &mut live, &bridge_tx).await {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(_)) => continue,
                },
                _ = resync_requested(&resync), if live.resyncable() => {
                    if !send_resync(&session, &identity, &mut live, &bridge_tx).await {
                        break;
                    }
                }
                changed = acked_rx.changed(), if ack_open => match changed {
                    Ok(()) => {
                        let offset = *acked_rx.borrow_and_update();
                        if bridge_tx.send(Ok(identity.ack_frame(offset))).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => ack_open = false,
                },
                _ = pty_done.changed() => break,
            }
        }
    });
}

/// Resync `live` and send the snapshot frame. `false` when the bridge must stop: the terminal or
/// the client is gone, or the screen could not be snapshotted (the error is sent to the client
/// first).
async fn send_resync(
    session: &Weak<dyn TerminalSession>,
    identity: &FrameIdentity,
    live: &mut LiveOutput,
    tx: &mpsc::Sender<Result<SessionTerminalOutput, Status>>,
) -> bool {
    let Some(session) = session.upgrade() else {
        return false;
    };
    let outcome = live.resync(session.as_ref(), identity);
    let failed = outcome.is_err();
    tx.send(outcome).await.is_ok() && !failed
}

fn req_initial_cols_as_u16(c: u32) -> u16 {
    c.clamp(1, u16::MAX as u32) as u16
}

fn req_initial_rows_as_u16(r: u32) -> u16 {
    r.clamp(1, u16::MAX as u32) as u16
}

/// Coerce a raw `mode` field (prost represents enum fields as `i32`) to [`StreamReplayMode`],
/// defaulting unknown values to [`StreamReplayMode::Tail`] so a malformed request still opens a
/// usable stream.
fn replay_mode_from_i32(mode: i32) -> StreamReplayMode {
    match mode {
        x if x == StreamReplayMode::FromOffset as i32 => StreamReplayMode::FromOffset,
        x if x == StreamReplayMode::Snapshot as i32 => StreamReplayMode::Snapshot,
        _ => StreamReplayMode::Tail,
    }
}

/// Serve `StreamSessionTerminalIO` (bidi): the open frame (`first`) carries the same replay
/// selection as [`StreamTerminalOutputRequest`] plus identity/control, so a bidi client gets
/// replay-once-at-init / resume-by-offset on the same connection that carries its input.
///
/// Runs the shared [`open_replay_ack_live`] sequence for the OUTPUT side, then forwards the first
/// message's `data` and every subsequent input chunk to the PTY stdin via
/// [`TerminalSession::send_input`] (so the bidi client also receives input-offset ACKs) — see
/// [`spawn_input_forwarder`] for how the control lease gates each chunk.
///
/// Opening is watching, so it needs no lease. The caller remains responsible for auth
/// (session-token resolution + OS-user mapping) and for zeroing the first message's grid when the
/// opener may not drive the session.
pub async fn serve_stream_session_terminal_io_with<S, F, Fut>(
    session: Arc<dyn TerminalSession>,
    session_id: String,
    first: SessionTerminalInput,
    in_stream: S,
    verify_control: F,
    initial_frame_bytes: usize,
) -> Result<mpsc::Receiver<Result<SessionTerminalOutput, Status>>, Status>
where
    S: Stream<Item = Result<SessionTerminalInput, Status>> + Unpin + Send + 'static,
    F: Fn(&str, &str) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = bool> + Send,
{
    let (tx, rx) = mpsc::channel(TERMINAL_OUTPUT_CHANNEL_CAPACITY);

    // Output side: the shared open/replay/catch-up/ack/live sequence. The open frame names the
    // terminal the caller resolved this `session` from, so its frames carry the same identity as the
    // split `StreamTerminalOutput` variant's.
    let identity = FrameIdentity::new(&session_id, &first.terminal_id);
    let resync = Arc::new(Notify::new());
    open_replay_ack_live(
        Arc::clone(&session),
        tx.clone(),
        identity.clone(),
        OpenSelection {
            mode: replay_mode_from_i32(first.mode),
            from_offset: first.from_offset,
            initial_cols: first.initial_cols,
            initial_rows: first.initial_rows,
            resync: Some(Arc::clone(&resync)),
        },
        initial_frame_bytes,
    )
    .await?;

    // The input half: the first message's data and every later chunk, each judged on its own.
    spawn_input_forwarder(
        session,
        session_id,
        first,
        in_stream,
        verify_control,
        OutputHalf {
            identity,
            frames: tx.downgrade(),
            resync,
        },
    );

    Ok(rx)
}

/// What the bidi input half can say back to the output half: a refusal frame, or a request for a
/// fresh snapshot.
struct OutputHalf {
    identity: FrameIdentity,
    /// Weak, so the forwarder does not keep the output half open after the child exits.
    frames: mpsc::WeakSender<Result<SessionTerminalOutput, Status>>,
    resync: Arc<Notify>,
}

/// Forward the bidi stream's input — the first message's data, then every later chunk — to the
/// PTY's stdin, one chunk at a time, until the client stream ends or errors.
///
/// Writing is what the control lease guards; reading is not. On a session that
/// [`TerminalSession::requires_control`], a chunk carrying data under a token that does not hold the
/// lease never reaches stdin and is answered with a refusal frame on the output half. That includes
/// a resize, which travels as an OSC in the data. The stream stays open either way, so a watcher
/// keeps receiving output and a screen that re-claims control resumes typing on the same stream.
///
/// A message with `request_snapshot` set also signals the output half to resync, after its own
/// data was applied. Asking is a read, so it needs no lease.
fn spawn_input_forwarder<S, F, Fut>(
    session: Arc<dyn TerminalSession>,
    session_id: String,
    first: SessionTerminalInput,
    in_stream: S,
    verify_control: F,
    output: OutputHalf,
) where
    S: Stream<Item = Result<SessionTerminalInput, Status>> + Unpin + Send + 'static,
    F: Fn(&str, &str) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = bool> + Send,
{
    let control_gated = session.requires_control();
    tokio::spawn(async move {
        use tokio_stream::StreamExt;
        let mut chunks = tokio_stream::once(Ok(first)).chain(in_stream);
        while let Some(Ok(msg)) = chunks.next().await {
            let request_snapshot = msg.request_snapshot;
            if !msg.data.is_empty() {
                let stream_open = forward_chunk(
                    &session,
                    &session_id,
                    msg,
                    control_gated,
                    &verify_control,
                    &output,
                )
                .await;
                if !stream_open {
                    break;
                }
            }
            // A read, not a write: no lease needed, and it follows the message's own data so the
            // snapshot's sequence point covers it.
            if request_snapshot {
                output.resync.notify_one();
            }
        }
    });
}

/// Judge one chunk carrying data: send it to the PTY, or answer it with a refusal frame. `false`
/// when the output half is gone and the forwarder should stop.
async fn forward_chunk<F, Fut>(
    session: &Arc<dyn TerminalSession>,
    session_id: &str,
    msg: SessionTerminalInput,
    control_gated: bool,
    verify_control: &F,
    output: &OutputHalf,
) -> bool
where
    F: Fn(&str, &str) -> Fut,
    Fut: Future<Output = bool>,
{
    if control_gated && !verify_control(session_id, &msg.control_token).await {
        let refusal = output
            .identity
            .refusal_frame(msg.input_offset, INPUT_REFUSED);
        return match output.frames.upgrade() {
            Some(frames) => frames.send(Ok(refusal)).await.is_ok(),
            None => false,
        };
    }
    session.send_input(Bytes::from(msg.data), msg.input_offset);
    true
}

/// Serve `GetTerminalHistory`: one FORWARD chunk of older output starting at `from_offset`, bounded
/// above by `until_offset` (the anchor; 0 = until the capture tip), then the stream closes. The
/// chunk's `at_end` flag terminates the progressive, append-only forward fill.
pub async fn serve_get_terminal_history(
    store: &dyn TerminalSessionStore,
    req: GetTerminalHistoryRequest,
) -> Result<mpsc::Receiver<Result<TerminalHistoryChunk, Status>>, Status> {
    serve_get_terminal_history_with(store, req, DEFAULT_INITIAL_FRAME_BYTES).await
}

/// Same as [`serve_get_terminal_history`] with an explicit default `max_bytes` when the request
/// leaves it at zero. Used by tests.
pub async fn serve_get_terminal_history_with(
    store: &dyn TerminalSessionStore,
    req: GetTerminalHistoryRequest,
    default_max_bytes: usize,
) -> Result<mpsc::Receiver<Result<TerminalHistoryChunk, Status>>, Status> {
    let terminal_id = resolved_terminal_id(&req.terminal_id).to_string();
    let session = store
        .get_terminal(&req.session_id, &terminal_id)
        .await
        .ok_or_else(|| Status::not_found("terminal not found or not running"))?;

    let max_bytes = if req.max_bytes == 0 {
        default_max_bytes
    } else {
        req.max_bytes as usize
    };

    let (tx, rx) = mpsc::channel(1);
    let chunk = session
        .capture()
        .lock()
        .map(|cap| {
            // A windowed fill starts no older than the window the client's page scrollback
            // retains; an unwindowed one starts exactly where the client asked.
            let from_offset = if req.window_lines > 0 {
                req.from_offset
                    .max(cap.window_start_offset(req.window_lines))
            } else {
                req.from_offset
            };
            cap.replay_from(from_offset, req.until_offset, max_bytes)
        })
        .unwrap_or_else(|_| tddy_task_terminal::CaptureChunk {
            data: Vec::new(),
            start_offset: 0,
            end_offset: 0,
            at_oldest: true,
            at_end: true,
        });
    let _ = tx
        .send(Ok(TerminalHistoryChunk {
            data: chunk.data,
            start_offset: chunk.start_offset,
            end_offset: chunk.end_offset,
            at_oldest: chunk.at_oldest,
            at_end: chunk.at_end,
        }))
        .await;
    Ok(rx)
}

/// Serve `SendTerminalInput`: forward the input bytes (with OSC-resize interception) to the PTY and
/// acknowledge the cumulative input offset.
pub async fn serve_send_terminal_input(
    store: &dyn TerminalSessionStore,
    req: crate::proto::terminal_session::SessionTerminalInput,
) -> Result<crate::proto::terminal_session::SendTerminalInputResponse, Status> {
    let terminal_id = resolved_terminal_id(&req.terminal_id).to_string();
    let session = store
        .get_terminal(&req.session_id, &terminal_id)
        .await
        .ok_or_else(|| Status::not_found("terminal not found or not running"))?;
    Ok(serve_send_terminal_input_to(&session, req))
}

/// Same as [`serve_send_terminal_input`] for a caller that has already resolved the terminal —
/// which the served surface has, because whether the call needs a control token at all is
/// [`TerminalSession::requires_control`]'s answer and only the resolved terminal can give it.
pub fn serve_send_terminal_input_to(
    session: &Arc<dyn TerminalSession>,
    req: crate::proto::terminal_session::SessionTerminalInput,
) -> crate::proto::terminal_session::SendTerminalInputResponse {
    if !req.data.is_empty() {
        session.send_input(Bytes::from(req.data), req.input_offset);
    }
    crate::proto::terminal_session::SendTerminalInputResponse {}
}
