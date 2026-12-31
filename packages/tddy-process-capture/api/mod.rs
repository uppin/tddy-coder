//! What other modules may know of a process capture: what is asked of it, what it wrote, and the
//! port that takes it. `tddy-process-capture` implements it; a wiring node passes the
//! implementation in.

mod capture;

pub use capture::{
    AgentCapturer, CaptureReport, CaptureRequest, CaptureTrigger, ToolOutcome, ToolStatus,
    DEFAULT_TOOL_TIMEOUT,
};
