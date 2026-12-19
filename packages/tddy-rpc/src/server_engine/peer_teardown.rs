//! Releasing a departed peer without letting its teardown hold anyone up (`#deaf-peer` 2/5).
//!
//! 2026-12-12 the daemon's RPC participant went deaf for good: its serve loop awaited a departed
//! peer's teardown, the teardown awaited every aborted forward with no bound, and one forward was
//! inside a blocking call — where a tokio abort cannot land — so the loop never read another frame.
//!
//! Teardown is therefore two steps. [`ServerEngine::detach_peer`] takes everything the engine holds
//! for the peer out of the engine — quick, and safe to run on the loop: once it returns, a call the
//! peer makes after reconnecting under the same identity starts fresh and is never part of this
//! teardown. [`PeerTeardown::finish`] then aborts the detached forwards and awaits each **within a
//! bound**, off the loop; a forward still running at the bound is left behind with a warning that
//! names it.

use std::time::Duration;

use tokio::task::JoinHandle;

use super::ServerEngine;
use crate::bridge::RpcService;

/// How long [`PeerTeardown::finish`] waits for a departed peer's aborted forwards before it leaves
/// the rest behind.
pub const PEER_TEARDOWN_BOUND: Duration = Duration::from_secs(5);

/// A departed peer's forwards, detached from the engine and not yet finished.
pub struct PeerTeardown {
    peer: String,
    /// Each forward with its `service/method` label.
    forwards: Vec<(String, JoinHandle<()>)>,
}

impl PeerTeardown {
    /// Abort every detached forward and wait for each to end, for at most `within` in all. Returns
    /// the `service/method` of each forward still running at the bound — logged as a warning —
    /// which nothing can stop from here: it is inside a call an abort cannot reach.
    pub async fn finish(self, within: Duration) -> Vec<String> {
        // TODO(serve-loop): implement
        let _ = (&self.peer, &self.forwards, within);
        unimplemented!("TODO(serve-loop): PeerTeardown::finish")
    }
}

impl<S: RpcService> ServerEngine<S> {
    /// Take everything held for `peer` out of the engine — its live bidi sessions, its
    /// half-accumulated multi-message calls and its in-flight forwards — and hand the forwards back
    /// to be finished. Dropping a bidi session's input is how its handler learns to stop.
    ///
    /// Runs no forward to completion, so a serve loop may await it; the caller finishes the
    /// returned teardown off the loop.
    pub async fn detach_peer(&self, peer: &str) -> PeerTeardown {
        // TODO(serve-loop): implement
        let _ = peer;
        unimplemented!("TODO(serve-loop): ServerEngine::detach_peer")
    }
}
