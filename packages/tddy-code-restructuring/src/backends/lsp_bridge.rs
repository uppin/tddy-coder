//! Synchronous LSP transport over an existing [`LspClient`].
//!
//! [`RustBackend::from_lsp_client`] stores a long-running client from `tddy-lsp` rather than
//! spawning rust-analyzer itself. The backend's request loop is synchronous; this bridge blocks
//! the current tokio runtime handle on the client's async methods.
//!
//! **Every request is driven by the run's cancellation token**, through
//! [`LspClient::request_abandonable`] rather than `request_raw`. That is the difference between a
//! run that can be interrupted and one that cannot: the backend's poll loops look at the token
//! beside each sleep, but a request *in flight* blocks this thread inside the transport, where no
//! such check runs. A run wedged there used to be unreachable until the client's per-request bound
//! expired — which is why that bound had to be minutes, and why a second `^C` did nothing.
//! Abandoning also sends `$/cancelRequest`, so the server stops computing an answer nobody will
//! read.

use crate::{RestructureError, Result};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tddy_lsp::client::LspClient;
use tddy_lsp::LspError;
use tokio_util::sync::CancellationToken;

use super::rust::WAIT_HEARTBEAT;

/// Wraps a shared [`LspClient`] with blocking `request` / `notify` entry points.
#[derive(Clone)]
pub struct LspClientBridge {
    client: Arc<LspClient>,
    /// How a request in flight learns that its caller has stopped waiting.
    cancel: CancellationToken,
    /// How often a request in flight says what it is waiting for. Not a budget: nothing ends a
    /// request at it.
    wait_heartbeat: Duration,
}

impl LspClientBridge {
    pub fn new(client: Arc<LspClient>, cancel: CancellationToken) -> Self {
        Self {
            client,
            cancel,
            wait_heartbeat: WAIT_HEARTBEAT,
        }
    }

    /// Point this bridge at another run's token.
    ///
    /// For a backend whose token arrives after it was built — [`RustBackend::with_cancellation`] is
    /// the case — because a bridge left holding the token it was constructed with would keep every
    /// request beyond the reach of the run that actually owns it.
    pub fn set_cancellation(&mut self, cancel: CancellationToken) {
        self.cancel = cancel;
    }

    /// Say what a request in flight is waiting for every `every`, instead of every
    /// [`WAIT_HEARTBEAT`]. Set by [`RustBackend::with_wait_heartbeat`], for the same reason it
    /// sets the backend's own: the cadence is a collaborator, not a budget.
    pub fn set_wait_heartbeat(&mut self, every: Duration) {
        self.wait_heartbeat = every;
    }

    /// Send a request and return its `result` field, giving up as soon as the run is cancelled.
    pub fn request(&self, method: &str, params: Value) -> Result<Value> {
        self.request_narrated(method, params, || Ok(()))
    }

    /// [`Self::request`], telling `on_heartbeat` each time the request has been in flight for
    /// another [`Self::wait_heartbeat`]. Where it refuses, the request is abandoned, the server told
    /// so, and the refusal returned.
    ///
    /// The request future is pinned and polled in slices of the heartbeat rather than awaited
    /// whole, because the ticker has to run *outside* the runtime context: a front end whose sink
    /// sends into a channel with `blocking_send` would panic inside `block_on`, and a request
    /// against a cold index lasts minutes — exactly the wait that used to say nothing at all.
    pub fn request_narrated(
        &self,
        method: &str,
        params: Value,
        mut on_heartbeat: impl FnMut() -> Result<()>,
    ) -> Result<Value> {
        let handle = tokio::runtime::Handle::current();
        // Ends with the run's token, and by itself when this one request is given up.
        let given_up = self.cancel.child_token();
        let request = self
            .client
            .request_abandonable(method, params, given_up.cancelled());
        tokio::pin!(request);
        loop {
            let slice = handle
                .block_on(async { tokio::time::timeout(self.wait_heartbeat, &mut request).await });
            match slice {
                Ok(outcome) => return outcome.map_err(map_lsp_error),
                // The request is still in flight; the slice is what a beat is measured against.
                Err(_still_waiting) => {
                    if let Err(refusal) = on_heartbeat() {
                        given_up.cancel();
                        // Abandoned at once, so this only sends the server its cancellation.
                        let _abandoned = handle.block_on(&mut request);
                        return Err(refusal);
                    }
                }
            }
        }
    }

    /// Every server notification received since the last call, oldest first, followed by the
    /// server's latest `experimental/serverStatus`.
    ///
    /// The status is appended even when it was drained long ago, because the client is shared: on
    /// a warm server an earlier run — or the daemon's first request — has already taken the
    /// transitions, and the server does not repeat them. Folding the latest one in last leaves a
    /// fold of this list at the server's current health and quiescence, which is what a backend
    /// deciding whether to trust its answers has to know. Folding it twice is harmless: a status is
    /// a state, not an event.
    pub fn notifications_to_fold(&self) -> Vec<Value> {
        let mut notifications = self.client.drain_notifications();
        notifications.extend(self.client.server_status());
        notifications
    }

    /// What a wait on the shared client's server is refused with once that server has exited, and
    /// `None` while it can still answer.
    pub(super) fn exit_refusal(&self) -> Option<RestructureError> {
        self.client
            .how_it_ended()
            .map(|how| map_lsp_error(LspError::ServerExited(how)))
    }

    /// The workspace root the shared client's server was initialized against, as a `file://` uri.
    pub fn root_uri(&self) -> &str {
        self.client.root_uri()
    }

    /// The `initialize` result the shared client negotiated with the server.
    pub fn handshake(&self) -> Value {
        self.client.handshake()
    }

    /// `workspace/executeCommand` of `command`, giving up as soon as the run is cancelled; the
    /// command's answer with every edit the server asked this client to apply while it ran.
    pub(super) fn execute(
        &self,
        command: &str,
        arguments: Vec<Value>,
    ) -> Result<tddy_lsp::client::ExecutedCommand> {
        tokio::runtime::Handle::current().block_on(async {
            tokio::select! {
                executed = self.client.execute_command(command, arguments) => {
                    executed.map_err(map_lsp_error)
                }
                () = self.cancel.cancelled() => Err(map_lsp_error(LspError::Abandoned)),
            }
        })
    }

    /// [`LspClient::describe_root_again`], giving up as soon as the run is cancelled, telling
    /// `on_heartbeat` each time it has taken another [`Self::wait_heartbeat`].
    pub(super) fn describe_root_again(&self, mut on_heartbeat: impl FnMut()) -> Result<bool> {
        let handle = tokio::runtime::Handle::current();
        let describing = async {
            tokio::select! {
                told = self.client.describe_root_again() => told.map_err(|error| match error {
                    // The workspace could not be described, or the server would not take it.
                    LspError::Protocol(reason) => RestructureError::ServerDefect(reason),
                    other => map_lsp_error(other),
                }),
                () = self.cancel.cancelled() => Err(map_lsp_error(LspError::Abandoned)),
            }
        };
        tokio::pin!(describing);
        loop {
            let slice = handle.block_on(async {
                tokio::time::timeout(self.wait_heartbeat, &mut describing).await
            });
            match slice {
                Ok(outcome) => return outcome,
                Err(_still_waiting) => on_heartbeat(),
            }
        }
    }

    /// Send a notification.
    pub fn notify(&self, method: &str, params: Value) -> Result<()> {
        tokio::runtime::Handle::current()
            .block_on(self.client.notify_raw(method, params))
            .map_err(map_lsp_error)
    }
}

/// LSP `ContentModified` — rust-analyzer's "the document changed under this request, ask again".
const CONTENT_MODIFIED: i64 = -32801;

/// JSON-RPC `InternalError` — what rust-analyzer answers when a request handler panicked. The
/// server's defect, not the plan's.
const INTERNAL_ERROR: i64 = -32603;

/// Classify a transport failure by whether waiting can fix it.
///
/// Only [`RestructureError::ServerCatchingUp`] is retried by the backend's assist and settle
/// loops, so anything retryable that lands anywhere else skips those loops entirely — which is
/// how a slow index came to be reported as a malformed plan.
pub(super) fn map_lsp_error(error: LspError) -> RestructureError {
    match error {
        // The server asking to be asked again. The self-spawned transport has always mapped
        // this; the bridge dropped it, leaving the settle loop dead on this path.
        LspError::Server {
            code: CONTENT_MODIFIED,
            ..
        } => RestructureError::ServerCatchingUp,
        // A request that outlived its wait. The plan is not at fault and the anchors are not
        // wrong; the index was not ready, which is precisely what the retry loops wait out.
        LspError::Timeout => RestructureError::ServerCatchingUp,
        // The run's own token ended this request. Deliberately *not* `ServerCatchingUp`: that is
        // the one thing the settle loop retries, and re-asking a server on behalf of a caller who
        // has gone is the opposite of what cancelling meant. It is also not a failure of the
        // server, so it must not read as one.
        LspError::Abandoned => RestructureError::CallerStopped,
        // The server is gone. Waiting for it is pointless, and the plan is not at fault.
        LspError::ServerExited(how) => RestructureError::ServerDefect(format!(
            "rust-analyzer exited before it answered: {how}"
        )),
        // The server's handler panicked. Reading it as a malformed plan sends the author to edit a
        // plan that was correct.
        LspError::Server {
            code: INTERNAL_ERROR,
            message,
        } => RestructureError::ServerDefect(format!(
            "rust-analyzer failed answering this request: {message}"
        )),
        other => RestructureError::MalformedPlan(format!("lsp: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that died is not a defect of the plan, and nothing is gained by waiting for it: the
    /// report is the server's own exit, so that nobody goes and edits anchors that were right.
    #[test]
    fn reports_a_server_that_exited_as_the_servers_defect_saying_how_it_ended() {
        // Given a request whose server exited under it
        let exited = LspError::ServerExited("exit status: 101".to_string());

        // When it is classified
        let error = map_lsp_error(exited);

        // Then it is the server's defect, with the exit in it
        assert_eq!(
            format!("{error:?}"),
            format!(
                "{:?}",
                RestructureError::ServerDefect(
                    "rust-analyzer exited before it answered: exit status: 101".to_string()
                )
            )
        );
    }

    /// A request that outlived its wait is a slow index, not a defective plan. Reporting it as
    /// `MalformedPlan` sends the reader to rewrite anchors that were never wrong, and — because
    /// only `ServerCatchingUp` is retried — skips the retry loop that waits an index out.
    #[test]
    fn treats_a_timeout_as_a_server_still_catching_up() {
        // Given a request that timed out
        let error = map_lsp_error(LspError::Timeout);

        // Then it is retryable rather than a plan defect
        assert!(
            matches!(error, RestructureError::ServerCatchingUp),
            "expected ServerCatchingUp, got {error:?}"
        );
    }

    /// `ContentModified` is rust-analyzer asking to be asked again. The self-spawned transport
    /// has always mapped it; the bridge dropped it, which left `request_settled`'s retry loop
    /// dead on this path.
    #[test]
    fn treats_content_modified_as_a_server_still_catching_up() {
        // Given the server answering with `ContentModified`
        let error = map_lsp_error(LspError::Server {
            code: -32801,
            message: "content modified".to_string(),
        });

        // Then it is retryable rather than a plan defect
        assert!(
            matches!(error, RestructureError::ServerCatchingUp),
            "expected ServerCatchingUp, got {error:?}"
        );
    }

    /// rust-analyzer panicking inside a request handler (`-32603`) is the server's defect. Read as
    /// `plan is malformed`, it sent the author of #524's plan 16 to edit a plan that was correct.
    #[test]
    fn a_server_that_panics_answering_is_the_servers_defect_not_a_malformed_plan() {
        // Given the server answering a request with a panic
        let error = map_lsp_error(LspError::Server {
            code: -32603,
            message: "request handler panicked: called `Option::unwrap()` on a `None` value"
                .to_string(),
        });

        // Then it reads as the server's answer being unusable, quoting the panic
        assert_eq!(
            error.to_string(),
            "rust-analyzer's answer was unusable: rust-analyzer failed answering this request: \
             request handler panicked: called `Option::unwrap()` on a `None` value"
        );
    }

    /// A cancelled run must not be reported as a defective plan, and must not be *retried*:
    /// `ServerCatchingUp` is the only refusal the settle loop re-asks on, and re-asking a server
    /// for a caller who has gone is the opposite of what cancelling meant.
    #[test]
    fn treats_an_abandoned_request_as_the_caller_stopping_rather_than_a_server_fault() {
        // Given a request the run's own token ended
        let error = map_lsp_error(LspError::Abandoned);

        // Then it names the caller, and is not the one refusal the settle loop retries
        assert!(
            matches!(error, RestructureError::CallerStopped),
            "expected CallerStopped, got {error:?}"
        );
    }

    /// Every other server error is a real failure and must keep naming itself, rather than
    /// being retried until the budget runs out and reported as an absent assist.
    #[test]
    fn reports_any_other_server_error_verbatim() {
        // Given the server answering with an error that is neither a panic nor a retryable state
        let error = map_lsp_error(LspError::Server {
            code: -32000,
            message: "request failed".to_string(),
        });

        // Then the code and message survive into the reported failure
        match error {
            RestructureError::MalformedPlan(message) => {
                assert!(message.contains("-32000"), "{message}");
                assert!(message.contains("request failed"), "{message}");
            }
            other => panic!("expected MalformedPlan, got {other:?}"),
        }
    }
}
