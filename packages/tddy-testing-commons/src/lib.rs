//! Shared test infrastructure for the tddy workspace.
//!
//! Add as a `[dev-dependencies]` entry in any crate that needs test builders, fakes, or
//! assertion helpers:
//!
//! ```toml
//! [dev-dependencies]
//! tddy-testing-commons = { path = "../tddy-testing-commons" }
//! ```
//!
//! Tests that need the OS account they run as call [`os_user::this_os_user`]: the one, thread-safe
//! passwd lookup, safe for tests that run at the same time in one process.

pub mod dependency_graph;
pub mod fs;
#[cfg(unix)]
pub mod gh_cli;
pub mod git_stub;
#[cfg(unix)]
pub mod os_user;
pub mod process_env;
#[cfg(unix)]
pub mod remote_target;
pub mod stub_http;
pub mod stub_http_routed;
pub mod stub_scripts;
pub mod wait;

// Root-level re-exports for ergonomic imports in test files.
pub use fs::{tddy_test_home, temp_session_dir};
pub use stub_http::{
    a_stub_http_endpoint_answering_ok, a_stub_http_endpoint_that_never_answers, StubHttpEndpoint,
};
pub use stub_http_routed::{
    a_stub_http_endpoint_replying_in_sequence, a_stub_http_endpoint_routing, RecordedRequest,
    RoutedStubHttpEndpoint,
};
pub use stub_scripts::{
    a_stub_agent_script, appended_invocation_count, read_last_appended_argv, read_recorded_argv,
    read_recorded_argv_value_after, StubAgentScript,
};
pub use wait::{eventually, eventually_awaiting, eventually_blocking};

/// Convenience re-export so converted tests have one path for pretty diffs.
pub use pretty_assertions::assert_eq;
pub use pretty_assertions::assert_ne;
pub use pretty_assertions::assert_str_eq;
