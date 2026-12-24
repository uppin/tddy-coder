//! A session worktree cut a test holds open (`#bazel-rust-2` 16/19): the start's real cut, on the
//! stub git, that then waits for the test before it returns.
//!
//! What a test of the start lifecycle needs is a start parked inside its worktree step for as long
//! as the test says — to read it as running, cancel it, let its deadline pass, or list it — and
//! then to let it finish. A `post-checkout` hook used to do that, which needed a git that runs
//! hooks and polled a file. [`a_held_worktree_cut`] does it through the start's own port
//! ([`tddy_core::WorktreeCut`]): the cut is made in full, `began` reports the worktree it made, and
//! the cut returns only once [`HeldCuts::release`] is called — or the [`HeldCuts`] is dropped, so
//! a test that fails while a cut is held never leaves a start blocked.
//!
//! ```ignore
//! let (cut, held) = a_held_worktree_cut().build();
//! let host = a_session_host(config).with_worktree_cut(cut);
//! // … start a session …
//! let worktree = held.began().await;
//! // … the start is in its worktree step …
//! held.release();
//! ```

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use tddy_core::{GitWorktreeCut, WorktreeCut, WorktreeCutRequest};
use tokio::sync::mpsc;

/// A held cut, to configure: [`a_held_worktree_cut`].
pub struct HeldWorktreeCutBuilder {
    leaves: Option<String>,
    only_the_first: bool,
    open_until_held: bool,
}

/// A cut that holds every start in its worktree step until released.
pub fn a_held_worktree_cut() -> HeldWorktreeCutBuilder {
    HeldWorktreeCutBuilder {
        leaves: None,
        only_the_first: false,
        open_until_held: false,
    }
}

impl HeldWorktreeCutBuilder {
    /// Leave an untracked file named `file` in each worktree the cut makes, as an agent would —
    /// one `git worktree remove` refuses without `--force`.
    pub fn leaving_in_the_worktree(mut self, file: &str) -> Self {
        self.leaves = Some(file.to_string());
        self
    }

    /// Hold only the first cut; every later one returns as soon as it is made.
    pub fn holding_only_the_first(mut self) -> Self {
        self.only_the_first = true;
        self
    }

    /// Let every cut through, unheld and unreported, until [`HeldCuts::hold_from_now`] — for a
    /// world whose own setup starts a session before the start under test.
    pub fn open_until_held(mut self) -> Self {
        self.open_until_held = true;
        self
    }

    /// The cut to give the host, and the handle the test holds and releases it by.
    pub fn build(self) -> (Arc<dyn WorktreeCut>, HeldCuts) {
        let gate = Arc::new(Gate::default());
        if self.open_until_held {
            gate.open();
        }
        let (began, began_rx) = mpsc::unbounded_channel();
        let cut = HeldWorktreeCut {
            git: GitWorktreeCut,
            gate: Arc::clone(&gate),
            began,
            leaves: self.leaves,
            only_the_first: self.only_the_first,
            held_once: AtomicBool::new(false),
        };
        let began = tokio::sync::Mutex::new(began_rx);
        (Arc::new(cut), HeldCuts { began, gate })
    }
}

struct HeldWorktreeCut {
    git: GitWorktreeCut,
    gate: Arc<Gate>,
    began: mpsc::UnboundedSender<PathBuf>,
    leaves: Option<String>,
    only_the_first: bool,
    held_once: AtomicBool,
}

impl WorktreeCut for HeldWorktreeCut {
    fn cut(&self, request: &WorktreeCutRequest<'_>) -> Result<PathBuf, String> {
        let worktree = self.git.cut(request)?;
        if let Some(file) = &self.leaves {
            std::fs::write(worktree.join(file), "")
                .map_err(|e| format!("leave {file} in {}: {e}", worktree.display()))?;
        }
        if self.gate.is_open() {
            return Ok(worktree);
        }
        let holds = !(self.only_the_first && self.held_once.swap(true, Ordering::SeqCst));
        // A test that stopped listening has released or dropped its handle; nothing to tell.
        let _ = self.began.send(worktree.clone());
        if holds {
            self.gate.wait_open();
        }
        Ok(worktree)
    }
}

/// The test's side of a held cut: when a cut began, and its release.
pub struct HeldCuts {
    began: tokio::sync::Mutex<mpsc::UnboundedReceiver<PathBuf>>,
    gate: Arc<Gate>,
}

impl HeldCuts {
    /// Wait for the next cut to be made and held; the worktree it made.
    pub async fn began(&self) -> PathBuf {
        self.began
            .lock()
            .await
            .recv()
            .await
            .expect("the held cut lives as long as the host that was given it")
    }

    /// Let every held cut return, and every later cut return as soon as it is made.
    pub fn release(&self) {
        self.gate.open();
    }

    /// Hold every cut made from now on, until [`HeldCuts::release`].
    pub fn hold_from_now(&self) {
        self.gate.close();
    }
}

impl Drop for HeldCuts {
    fn drop(&mut self) {
        self.gate.open();
    }
}

#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    opened: Condvar,
}

impl Gate {
    fn open(&self) {
        *self.open.lock().unwrap_or_else(|p| p.into_inner()) = true;
        self.opened.notify_all();
    }

    fn close(&self) {
        *self.open.lock().unwrap_or_else(|p| p.into_inner()) = false;
    }

    fn is_open(&self) -> bool {
        *self.open.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn wait_open(&self) {
        let mut open = self.open.lock().unwrap_or_else(|p| p.into_inner());
        while !*open {
            open = self.opened.wait(open).unwrap_or_else(|p| p.into_inner());
        }
    }
}
