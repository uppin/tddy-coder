//! Test builders, fakes and assertions for the backend types this crate owns
//! (behind the `testing` feature; `tddy_core::testing` re-exports them).
//!
//! Every constructor (`a_thing()`) returns a valid default value or a builder whose `.build()`
//! produces a valid value. Tests override only the fields relevant to the scenario.

use crate::backend::{InvokeRequest, InvokeResponse};
use tddy_session_store_api::api::error::BackendError;

pub use crate::backend::MockBackend;

// ─── InvokeResponse ─────────────────────────────────────────────────────────

/// Builder for [`InvokeResponse`].
pub struct InvokeResponseBuilder {
    output: String,
    exit_code: i32,
    session_id: Option<String>,
}

/// Start building an [`InvokeResponse`] with sensible defaults (empty output, exit 0, no session).
pub fn an_invoke_response() -> InvokeResponseBuilder {
    InvokeResponseBuilder {
        output: String::new(),
        exit_code: 0,
        session_id: None,
    }
}

impl InvokeResponseBuilder {
    pub fn with_output(mut self, output: impl Into<String>) -> Self {
        self.output = output.into();
        self
    }

    pub fn with_exit_code(mut self, code: i32) -> Self {
        self.exit_code = code;
        self
    }

    pub fn with_session_id(mut self, id: impl Into<String>) -> Self {
        self.session_id = Some(id.into());
        self
    }

    pub fn build(self) -> InvokeResponse {
        InvokeResponse {
            output: self.output,
            exit_code: self.exit_code,
            session_id: self.session_id,
            questions: vec![],
            raw_stream: None,
            stderr: None,
        }
    }
}

// ─── InvokeRequest ──────────────────────────────────────────────────────────

/// Start building an [`InvokeRequest`] from its `Default` impl.
/// Override only the fields relevant to the test.
pub fn an_invoke_request() -> InvokeRequest {
    InvokeRequest::default()
}

// ─── InvokeResponse assertions ───────────────────────────────────────────────

/// Extension trait for asserting on [`InvokeResponse`].
pub trait InvokeResponseAssertions {
    /// Assert the exit code equals `expected`.
    fn assert_exit_code(&self, expected: i32) -> &Self;

    /// Assert exit code is 0.
    fn assert_successful(&self) -> &Self {
        self.assert_exit_code(0)
    }

    /// Assert `output` contains `fragment`.
    fn assert_output_contains(&self, fragment: &str) -> &Self;

    /// Assert `output` is exactly `expected`.
    fn assert_output(&self, expected: &str) -> &Self;
}

impl InvokeResponseAssertions for InvokeResponse {
    fn assert_exit_code(&self, expected: i32) -> &Self {
        assert_eq!(
            self.exit_code, expected,
            "expected exit code {}, was {}",
            expected, self.exit_code
        );
        self
    }

    fn assert_output_contains(&self, fragment: &str) -> &Self {
        assert!(
            self.output.contains(fragment),
            "expected output to contain {:?}\nactual output: {:?}",
            fragment,
            self.output
        );
        self
    }

    fn assert_output(&self, expected: &str) -> &Self {
        assert_eq!(self.output.as_str(), expected, "output mismatch");
        self
    }
}

// ─── BackendError / Result assertions ────────────────────────────────────────

/// Asserts that `result` is `Err(BackendError)` and returns a fluent assert builder.
///
/// Panics immediately if the result is `Ok`.
pub fn assert_backend_error<T>(result: Result<T, BackendError>) -> BackendErrorAssert {
    match result {
        Err(e) => BackendErrorAssert(e),
        Ok(_) => panic!("expected a BackendError but the call succeeded"),
    }
}

/// Fluent assertion builder for [`BackendError`].
pub struct BackendErrorAssert(BackendError);

impl BackendErrorAssert {
    /// Assert the error message contains `fragment`.
    pub fn has_message_containing(self, fragment: &str) -> Self {
        let msg = format!("{}", self.0);
        assert!(
            msg.contains(fragment),
            "expected BackendError message to contain {:?}\nactual: {:?}",
            fragment,
            msg
        );
        self
    }

    /// Assert the error is the `BinaryNotFound` variant.
    pub fn is_binary_not_found(self) -> Self {
        assert!(
            matches!(self.0, BackendError::BinaryNotFound(_)),
            "expected BinaryNotFound but got: {:?}",
            self.0
        );
        self
    }

    /// Assert the error is the `InvocationFailed` variant.
    pub fn is_invocation_failed(self) -> Self {
        assert!(
            matches!(self.0, BackendError::InvocationFailed(_)),
            "expected InvocationFailed but got: {:?}",
            self.0
        );
        self
    }
}

/// Create a new [`MockBackend`] with no queued responses.
///
/// Call `.push_ok("…")` or `.push_response(…)` to enqueue responses before the test action.
pub fn mock_backend(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> MockBackend {
    MockBackend::new(fs)
}

/// Ergonomic wrapper: create a [`MockBackend`] pre-loaded with one `Ok` response.
///
/// ```
/// use tddy_agent_backend::testing::mock_backend_returning_ok;
/// let backend = mock_backend_returning_ok(tddy_fs_testing::disk_fs(), "{ \"output\": \"done\" }");
/// ```
pub fn mock_backend_returning_ok(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    output: impl Into<String>,
) -> MockBackend {
    let backend = MockBackend::new(fs);
    backend.push_ok(output);
    backend
}

/// Ergonomic wrapper: create a [`MockBackend`] pre-loaded with a sequence of `Ok` responses.
pub fn mock_backend_returning_outputs(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    outputs: &[&str],
) -> MockBackend {
    let backend = MockBackend::new(fs);
    for &output in outputs {
        backend.push_ok(output);
    }
    backend
}
