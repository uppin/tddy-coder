//! The documents this backend puts in front of the server, and handing each one back.
//!
//! Split out of `backends/rust.rs`, which is past its size budget.
//!
//! An open document is the server's authority on that file: rust-analyzer stops reading it from
//! disk until it is closed. So every document an operation opens is closed when the operation ends,
//! whatever it ended with. A server is often shared: `tddy-index-daemon` keeps one per root for as
//! long as it runs, and it serves backend after backend. A document left open outlives the run that
//! opened it, and it goes on answering for its file with whatever text that run sent last. That is
//! usually a trial import or a rehearsed text, not the tree.
//!
//! That is how plan 05 of the lifecycle destructure was refused three times over a correct path. An
//! earlier `check --deep` of plan 01 had left `connection_service.rs` open at a 999-line rehearsed
//! text of a 1,652-line file. Its seams had moved into modules whose files existed only in that
//! check's overlay, so for the server `connection_service::SplitStartFailure` was declared nowhere,
//! and `use super::super::SplitStartFailure;` resolved to nothing.

use std::time::Instant;

use serde_json::{json, Value};

use super::wait::{WaitStage, Waiting};
use super::{path_of, RustBackend};
use crate::Result;

impl RustBackend {
    /// Open `uri` at `text`, and remember that it is this backend's to close.
    ///
    /// The operation's first call shows the server the projected tree first (see [`projection`]); a
    /// projected file already open is sent its text again as a change, not as a second open.
    ///
    /// [`projection`]: super::projection
    pub(super) fn did_open(&mut self, uri: &str, text: &str) -> Result<()> {
        self.open_staged_projection(uri)?;
        if self.is_open_from_projection(uri) {
            return self.did_change(uri, text);
        }
        if !self.opened.iter().any(|open| open == uri) {
            self.opened.push(uri.to_string());
        }
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": self.document_language,
                    "version": 1,
                    "text": text
                }
            }),
        )
    }

    fn is_open_from_projection(&self, uri: &str) -> bool {
        self.root
            .as_deref()
            .is_some_and(|root| self.projection.lists(root, uri))
            && self.opened.iter().any(|open| open == uri)
    }

    /// Run one entry point, then close every document it opened, whatever it returned.
    ///
    /// When both fail, the entry point's own error is the one returned: it says what happened to
    /// the operation, and a close that failed after it only says the transport has gone too.
    pub(super) fn closing_what_it_opens<T>(
        &mut self,
        entry_point: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let outcome = entry_point(self);
        let closed = self.close_opened();
        let value = outcome?;
        closed.map(|()| value)
    }

    /// Close every document this backend has open, handing each file back to what is on disk.
    fn close_opened(&mut self) -> Result<()> {
        self.staged_projection.clear();
        self.hold_the_closes_until_loaded();
        for uri in std::mem::take(&mut self.opened) {
            self.notify(
                "textDocument/didClose",
                json!({ "textDocument": { "uri": uri } }),
            )?;
        }
        Ok(())
    }

    /// Wait for a loading server before closing, when an open document is not on disk.
    ///
    /// rust-analyzer 1.94.1 exits on a `didClose` of such a document that reaches it while it is
    /// still loading (rust-lang/rust-analyzer issue 19406). A plan's projected files are not on disk,
    /// and neither is a file removed since it was opened.
    ///
    /// Whatever ends the wait — the load, a caller that stopped waiting, a server gone silent or
    /// gone — the documents are closed next: one left open in a long-lived server answers for its
    /// file with this run's text for as long as that server runs.
    fn hold_the_closes_until_loaded(&mut self) {
        let Some(uri) = self
            .opened
            .iter()
            .find(|uri| !self.is_on_disk(uri))
            .cloned()
        else {
            return;
        };
        if let Err(error) = self.wait_out_the_load(&uri) {
            (self.progress)(&format!(
                "closing without having seen the server load: {error}"
            ));
        }
    }

    fn is_on_disk(&self, uri: &str) -> bool {
        path_of(uri).is_ok_and(|path| self.fs.metadata_follow(&path).is_ok())
    }

    /// Return once the server is not saying it is loading, or the caller has stopped waiting.
    fn wait_out_the_load(&mut self, uri: &str) -> Result<()> {
        let mut waiting = Waiting::begin(
            WaitStage::the_load_before_closing(uri),
            self.wait_heartbeat,
            Instant::now(),
        );
        loop {
            // Asked for what comes with the answer: what the server has said about its load.
            self.request_settled(
                "textDocument/documentSymbol",
                json!({ "textDocument": { "uri": uri } }),
            )?;
            if !self.chatter.loading()
                || !self.keep_waiting_unless_stalled(&mut waiting, uri, &Value::Null)?
            {
                return Ok(());
            }
        }
    }
}
