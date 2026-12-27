//! What the engine asks of a server that is still loading, and what it believes of it.
//!
//! A loading rust-analyzer answers from what it has read so far: an outline it has not read is
//! `null`, and a reference search or a rename can miss callers. So nothing that needs types is asked
//! of it, and an empty outline is not believed, until it says it has loaded.
//!
//! Every wait here ends: the server says it has loaded, the server exits, it says nothing new for
//! [`super::SilenceBounds::loading`], or the caller stops waiting.

use std::time::Instant;

use serde_json::{json, Value};

use super::{outline_is_empty, relative_to, RustBackend, WaitStage, Waiting};
use crate::Result;

/// The requests rust-analyzer computes types to answer, none of which is sent while it says it is
/// loading.
///
/// A loading server answers from what it has read so far, so a reference search or a rename asked
/// then can miss callers. Outlines are read from the syntax tree and are asked at any time.
const REQUESTS_THAT_NEED_TYPES: [&str; 7] = [
    "textDocument/hover",
    "textDocument/rename",
    "textDocument/codeAction",
    "codeAction/resolve",
    "textDocument/references",
    "textDocument/semanticTokens/full",
    "textDocument/diagnostic",
];

impl RustBackend {
    /// Take in what a shared client's server has said since last heard. Nothing to do for a server
    /// this backend spawned, which is only heard while an answer is read.
    pub(super) fn fold_what_the_server_sent(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        for notification in bridge.notifications_to_fold() {
            if let Some(line) = self.chatter.absorb(&notification) {
                (self.progress)(&line);
            }
        }
    }

    /// Hold `method` until the server has loaded, when it is one of [`REQUESTS_THAT_NEED_TYPES`].
    ///
    /// The waits for readiness cover the first load. This covers the ones after it: an operation
    /// that edits a manifest sets a ready server loading again, at whatever point it notices.
    pub(super) fn wait_out_a_load_before(&mut self, method: &str) -> Result<()> {
        if !REQUESTS_THAT_NEED_TYPES.contains(&method) {
            return Ok(());
        }
        // Every such request is about an open document.
        let Some(uri) = self.opened.last().cloned() else {
            return Ok(());
        };
        self.wait_out_the_load(&uri, WaitStage::the_load_before_asking(method))
    }

    /// Return once the server is not saying it is loading.
    ///
    /// Refused as every wait on a loading server is: [`crate::RestructureError::ServerStalled`] once
    /// it says nothing new for [`super::SilenceBounds::loading`], as an incomplete index when the
    /// caller stops waiting, and as the server's defect when it has exited.
    pub(super) fn wait_out_the_load(&mut self, uri: &str, stage: WaitStage) -> Result<()> {
        let started = Instant::now();
        let mut waiting = Waiting::begin(stage, self.wait_heartbeat, started);
        while self.still_loading(uri)? {
            if !self.keep_waiting_unless_stalled(&mut waiting, uri, &Value::Null)? {
                return Err(self.incomplete_index(waiting.stage(), started.elapsed()));
            }
        }
        Ok(())
    }

    /// Whether the server says it is loading, by the latest word it has sent.
    ///
    /// A server that has exited is refused: its last word may still be that it is loading.
    fn still_loading(&mut self, uri: &str) -> Result<bool> {
        self.fold_what_the_server_sent();
        if !self.chatter.loading() {
            return Ok(false);
        }
        match &self.bridge {
            // Nothing is sent to a shared client's server here, so its exit is read off the client.
            Some(bridge) => {
                if let Some(refusal) = bridge.exit_refusal() {
                    return Err(refusal);
                }
            }
            // A server this backend spawned is only heard while an answer is read, and the outline
            // is an answer that needs no type.
            None => {
                self.request_settled(
                    "textDocument/documentSymbol",
                    json!({ "textDocument": { "uri": uri } }),
                )?;
            }
        }
        Ok(self.chatter.loading())
    }

    /// The hover at `position`, or `null` without asking while the server says it is loading: the
    /// waits take no answer given then, and asking for one is what [`REQUESTS_THAT_NEED_TYPES`]
    /// forbids.
    pub(super) fn hover_once_loaded(&mut self, uri: &str, position: &Value) -> Result<Value> {
        if self.still_loading(uri)? {
            return Ok(Value::Null);
        }
        self.request_settled(
            "textDocument/hover",
            json!({ "textDocument": { "uri": uri }, "position": position }),
        )
    }

    /// The document's outline, once the server is able to give one.
    ///
    /// Until the server has loaded a file it answers `documentSymbol` with `null`, which reads
    /// exactly like a file that defines nothing. Believed, that answer makes `restructure anchors`
    /// refuse every item of every file, and makes a move survey no callers: it then writes the tree
    /// with every one of them still naming the old path.
    ///
    /// The opposite mistake is as real: a loop that waits for items never returns for a file that
    /// has none. So an outline with items is the server's answer whenever it arrives, and an empty
    /// one is believed once the server is not loading ([`Self::outline_is_the_servers_answer`]). A
    /// degraded index refuses rather than vouching for the emptiness. A loading server that says
    /// nothing new for [`super::SilenceBounds::loading`] is refused as
    /// [`crate::RestructureError::ServerStalled`], and one that exits fails the request. Otherwise
    /// the wait is ended only by the caller's cancellation, naming where the index got to.
    pub(super) fn settled_outline(&mut self, uri: &str) -> Result<Value> {
        let started = Instant::now();
        let file = relative_to(uri, &self.workspace_root()?)?;
        let mut waiting = Waiting::begin(
            WaitStage::the_outline_of(&file),
            self.wait_heartbeat,
            started,
        );
        loop {
            let symbols = self.request_settled(
                "textDocument/documentSymbol",
                json!({ "textDocument": { "uri": uri } }),
            )?;
            if self.outline_is_the_servers_answer(&symbols) {
                self.refuse_degraded_index()?;
                return Ok(symbols);
            }
            if !self.keep_waiting_unless_stalled(&mut waiting, uri, &Value::Null)? {
                return Err(self.incomplete_index(waiting.stage(), started.elapsed()));
            }
        }
    }

    /// Whether `symbols` is an answer about the file rather than the silence of a server still
    /// loading: it has items, or the server is not saying it is loading. A server that never reports
    /// its loading is therefore taken at its word, since there is nothing to wait for.
    ///
    /// Having been indexed is no exception: an operation that edits a manifest sets a ready server
    /// loading again.
    pub(super) fn outline_is_the_servers_answer(&self, symbols: &Value) -> bool {
        !outline_is_empty(symbols) || !self.chatter.loading()
    }
}
