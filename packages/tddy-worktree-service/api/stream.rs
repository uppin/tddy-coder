//! The server-stream adapter callers of a streaming RPC share.

use std::pin::Pin;
use std::task::{Context, Poll};

use tddy_rpc::Status;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_stream::Stream;

/// Stream adapter backed by an unbounded mpsc channel carrying `Result<T, Status>` items — for a
/// server-streaming RPC whose frames may carry a mid-stream status.
pub struct MpscResultStream<T> {
    rx: UnboundedReceiver<Result<T, Status>>,
}

impl<T> From<UnboundedReceiver<Result<T, Status>>> for MpscResultStream<T> {
    fn from(rx: UnboundedReceiver<Result<T, Status>>) -> Self {
        Self { rx }
    }
}

impl<T> Stream for MpscResultStream<T> {
    type Item = Result<T, Status>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

impl<T> Unpin for MpscResultStream<T> {}

impl<T> MpscResultStream<T> {
    /// The channel behind the stream, for a caller that relays its items rather than polling them.
    pub fn into_receiver(self) -> UnboundedReceiver<Result<T, Status>> {
        self.rx
    }
}

/// Opaque by design: a stream's pending items are not inspectable without consuming them, so this
/// only names the adapter — enough for a `Result::expect_err` message on a handler that returns it.
impl<T> std::fmt::Debug for MpscResultStream<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MpscResultStream")
    }
}
