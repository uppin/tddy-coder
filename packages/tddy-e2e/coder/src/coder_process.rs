//! The `tddy-coder` program, started with the stub agent in a git repository of its own.

use crate::RemoteStream;

/// A `tddy-coder` that runs the stub agent, serves stdio and gRPC, and waits for its feature input.
pub fn a_coder() -> CoderLaunch {
    CoderLaunch::default()
}

/// How a `tddy-coder` is to be started.
#[derive(Debug, Default)]
pub struct CoderLaunch {
    recipe: Option<String>,
    prompt: Option<String>,
    stdio_only: bool,
}

impl CoderLaunch {
    /// The workflow recipe; without one the program picks its own default.
    pub fn recipe(mut self, name: &str) -> Self {
        self.recipe = Some(name.to_string());
        self
    }

    /// The feature input, given on the command line: the workflow starts at once.
    pub fn prompt(mut self, text: &str) -> Self {
        self.prompt = Some(text.to_string());
        self
    }

    /// No gRPC listener.
    pub fn stdio_only(mut self) -> Self {
        self.stdio_only = true;
        self
    }

    /// Starts the program and returns once every transport asked for is ready.
    ///
    /// The kernel picks the gRPC port (`--grpc 0`) and the program announces it in its log, so nothing is probed and no
    /// other process can take it.
    pub async fn start(self) -> CoderProcess {
        // TODO(e2e-rigs coder-rig): implement
        todo!("start tddy-coder as {self:?}")
    }
}

/// A running `tddy-coder`. Dropping it stops the program and deletes its repository, data and session.
#[derive(Debug)]
pub struct CoderProcess {}

impl CoderProcess {
    /// A `TddyRemote/Stream` call over gRPC. The program has subscribed it to its events when this returns.
    pub async fn remote_over_grpc(&self) -> RemoteStream {
        // TODO(e2e-rigs coder-rig): implement
        todo!("open TddyRemote/Stream over gRPC")
    }

    /// The `TddyRemote/Stream` call over the program's stdin and stdout. The program sees it with the first intent sent.
    ///
    /// Panics on a second use: the pipes belong to the first call.
    pub fn remote_over_stdio(&mut self) -> RemoteStream {
        // TODO(e2e-rigs coder-rig): implement
        todo!("open TddyRemote/Stream over stdio")
    }
}
