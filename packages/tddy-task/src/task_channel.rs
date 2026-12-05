use crate::task::ChannelKind;
use crate::terminal_capture::TerminalCapture;
use bytes::Bytes;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, mpsc, watch};

/// Bounded broadcast capacity for task channel output.
const CHANNEL_BROADCAST_CAPACITY: usize = 256;

/// Monotonic accumulator for the highest input byte offset applied to a channel's stdin.
///
/// Backs the terminal `SendTerminalInput` → `StreamTerminalOutput` acknowledgement: input carries a
/// cumulative byte `input_offset`; once applied, that offset is recorded here. [`record`](Self::record)
/// keeps the running maximum and returns whether the value advanced (so a caller only publishes an
/// ACK when there is something new to confirm); [`get`](Self::get) reads the current maximum.
/// Interior mutability (`AtomicU64`) plus the max semantics make it safe to share across the
/// ephemeral handles rebuilt per RPC call and tolerant of out-of-order input.
#[derive(Debug, Default)]
pub struct AppliedOffset {
    value: std::sync::atomic::AtomicU64,
}

impl AppliedOffset {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `offset`, keeping the maximum. Returns `true` iff the stored value increased.
    pub fn record(&self, offset: u64) -> bool {
        use std::sync::atomic::Ordering;
        let mut cur = self.value.load(Ordering::Relaxed);
        loop {
            if offset <= cur {
                return false;
            }
            match self
                .value
                .compare_exchange_weak(cur, offset, Ordering::AcqRel, Ordering::Relaxed)
            {
                Ok(_) => return true,
                Err(actual) => cur = actual,
            }
        }
    }

    /// The current running maximum (0 before any input is applied).
    pub fn get(&self) -> u64 {
        self.value.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// A single named I/O channel on a task.
///
/// Writers push bytes into the channel; multiple observers subscribe via `subscribe()`.
/// A bounded replay buffer allows late subscribers to receive already-emitted output.
/// Optionally accepts stdin bytes via `send_input()`.
pub struct TaskChannel {
    /// Short identifier used in `WatchTask` requests, e.g. `"0"`, `"make"`, `"qemu-img"`.
    pub channel_id: String,
    /// Human-readable label, e.g. `"stdout"`, `"make output"`.
    pub name: String,
    /// Whether this channel carries stdout, stderr, or combined output.
    pub kind: ChannelKind,
    output_tx: broadcast::Sender<Bytes>,
    capture: Arc<Mutex<TerminalCapture>>,
    stdin_tx: Option<mpsc::UnboundedSender<Bytes>>,
    /// Highest input offset applied to this channel's stdin (monotonic); the ACK source shared by
    /// every `PtyHandle` rebuilt for this terminal.
    applied_offset: Arc<AppliedOffset>,
    /// Publishes the applied offset to `StreamTerminalOutput` subscribers as it advances.
    acked_offset_tx: watch::Sender<u64>,
}

impl TaskChannel {
    /// Create a new task channel. If `stdin_rx` is provided the caller must drain it.
    pub fn new(
        channel_id: impl Into<String>,
        name: impl Into<String>,
        kind: ChannelKind,
    ) -> (Arc<Self>, Option<mpsc::UnboundedReceiver<Bytes>>) {
        let (output_tx, _) = broadcast::channel(CHANNEL_BROADCAST_CAPACITY);
        let (stdin_tx, stdin_rx) = mpsc::unbounded_channel();
        let channel = Arc::new(Self {
            channel_id: channel_id.into(),
            name: name.into(),
            kind,
            output_tx,
            capture: Arc::new(Mutex::new(TerminalCapture::new())),
            stdin_tx: Some(stdin_tx),
            applied_offset: Arc::new(AppliedOffset::new()),
            acked_offset_tx: watch::channel(0u64).0,
        });
        (channel, Some(stdin_rx))
    }

    /// Create a new output-only channel (no stdin).
    pub fn output_only(
        channel_id: impl Into<String>,
        name: impl Into<String>,
        kind: ChannelKind,
    ) -> Arc<Self> {
        let (output_tx, _) = broadcast::channel(CHANNEL_BROADCAST_CAPACITY);
        Arc::new(Self {
            channel_id: channel_id.into(),
            name: name.into(),
            kind,
            output_tx,
            capture: Arc::new(Mutex::new(TerminalCapture::new())),
            stdin_tx: None,
            applied_offset: Arc::new(AppliedOffset::new()),
            acked_offset_tx: watch::channel(0u64).0,
        })
    }

    /// PTY channel with stdin + broadcast output (label only; master handle in daemon).
    pub fn pty(
        channel_id: impl Into<String>,
        name: impl Into<String>,
    ) -> (Arc<Self>, Option<mpsc::UnboundedReceiver<Bytes>>) {
        Self::new(channel_id, name, ChannelKind::Pty)
    }

    /// Whether this channel accepts stdin input.
    pub fn accepts_input(&self) -> bool {
        self.stdin_tx.is_some()
    }

    /// Subscribe to live output bytes. The receiver misses bytes sent before subscription;
    /// use `replay_capture()` first to replay the buffer.
    pub fn subscribe(&self) -> broadcast::Receiver<Bytes> {
        self.output_tx.subscribe()
    }

    /// The output the process produced, as it produced it (bounded to
    /// [`TerminalCapture::CAPTURE_LIMIT_BYTES`]).
    ///
    /// Callers rendering this into a terminal want [`TerminalCapture::replay`] via
    /// [`Self::capture_arc`] instead: it prefixes the terminal modes still in effect, which a
    /// late subscriber's own VT would otherwise never learn about.
    pub fn replay_capture(&self) -> Vec<u8> {
        self.capture.lock().unwrap().buffered_bytes().to_vec()
    }

    /// Write bytes to the channel, appending to the replay buffer and broadcasting to subscribers.
    ///
    /// The broadcast happens while the capture lock is held: that makes append-then-send one step,
    /// so a reader that locks the capture, snapshots it and subscribes sees every byte exactly
    /// once, either in the snapshot or on its subscription (the sequence point).
    pub fn write(&self, data: Bytes) {
        let mut capture = self.capture.lock().unwrap();
        capture.append(&data);
        // Broadcast to subscribers — ignore "no receivers" errors (common for fast tasks).
        let _ = self.output_tx.send(data);
        drop(capture);
    }

    /// Send bytes to the stdin receiver (if this channel accepts input).
    /// Returns `false` if the channel has no stdin or the receiver is closed.
    pub fn send_input(&self, data: Bytes) -> bool {
        match &self.stdin_tx {
            Some(tx) => tx.send(data).is_ok(),
            None => false,
        }
    }

    /// Clone of the stdin sender (for bridging external writers to the PTY body).
    pub fn stdin_sender(&self) -> Option<mpsc::UnboundedSender<Bytes>> {
        self.stdin_tx.clone()
    }

    /// Clone of the broadcast sender (for legacy PTY subscribers).
    pub fn output_broadcast(&self) -> broadcast::Sender<Bytes> {
        self.output_tx.clone()
    }

    /// Shared capture buffer (for replay to late subscribers).
    pub fn capture_arc(&self) -> Arc<Mutex<TerminalCapture>> {
        Arc::clone(&self.capture)
    }

    /// Record that input up to cumulative byte `offset` has been applied to stdin, publishing the
    /// new maximum to `subscribe_acked_offset` observers when it advances. Returns whether it
    /// advanced. Shared across every `PtyHandle` rebuilt for this terminal, so an ACK published by
    /// the input path is seen by an already-open output stream.
    pub fn acknowledge_input(&self, offset: u64) -> bool {
        if self.applied_offset.record(offset) {
            // `send_replace` (not `send`) so the latest applied offset is retained even with no
            // current subscriber — a stream that opens later reads it as its initial watch value.
            self.acked_offset_tx.send_replace(self.applied_offset.get());
            true
        } else {
            false
        }
    }

    /// Subscribe to applied-input-offset changes — the ACK source for `StreamTerminalOutput`.
    /// The receiver's initial value is the current applied offset.
    pub fn subscribe_acked_offset(&self) -> watch::Receiver<u64> {
        self.acked_offset_tx.subscribe()
    }
}
