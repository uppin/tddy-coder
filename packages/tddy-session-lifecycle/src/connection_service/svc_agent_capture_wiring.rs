//! What captures an agent on a [`DaemonSessionHost`]: installed by the composition root, asked by
//! a stop that outlives its grace, by a shutdown and by the freeze watchdog.

use std::io;
use std::sync::Arc;

use tddy_process_capture_api::api::{AgentCapturer, CaptureReport, CaptureRequest};

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what captures an agent before it is killed, or when it goes quiet (builder
    /// pattern).
    pub fn with_agent_capturer(mut self, capturer: Arc<dyn AgentCapturer>) -> Self {
        self.ports.agent_capturer = capturer;
        self
    }
}

/// The capturer of a host that was handed none: every capture is refused, naming the builder that
/// installs one.
pub(super) struct NoAgentCapturer;

#[async_trait::async_trait]
impl AgentCapturer for NoAgentCapturer {
    async fn capture(&self, request: CaptureRequest) -> io::Result<CaptureReport> {
        Err(io::Error::other(format!(
            "pid {}: this host was given no agent capturer; the program that builds it installs \
             one with `DaemonSessionHost::with_agent_capturer`",
            request.root_pid
        )))
    }
}
