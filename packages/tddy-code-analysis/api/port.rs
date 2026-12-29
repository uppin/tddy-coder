//! The port a host runs analyses through.

use std::path::Path;

use crate::api::error::Result;
use crate::api::values::{CaptureProgress, DuplicateAnalysis, FunctionComplexity, JoinResult};

/// The four analyses. Synchronous: callers run them on a blocking thread. The filesystem and the
/// warm complexity scores are the implementation's own.
pub trait CodeAnalysis: Send + Sync {
    /// Capture per-test Rust coverage for the crate at `crate_path`, writing into `coverage_dir`.
    /// `cancelled` is checked before the build and before every test.
    fn capture_coverage(
        &self,
        crate_path: &Path,
        coverage_dir: &Path,
        cancelled: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(CaptureProgress<'_>),
    ) -> Result<()>;

    /// Write the coverage report and return the join it was built from.
    fn generate_report(&self, coverage_dir: &Path, crate_root: &Path) -> Result<JoinResult>;

    /// Write the duplicate-test pages under `out_dir` and return what was found.
    fn generate_duplicate_tests_report(
        &self,
        coverage_dir: &Path,
        out_dir: &Path,
        min_signature: usize,
        subset_ratio: f64,
        include_test_sources: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<DuplicateAnalysis>;

    /// The cyclomatic complexity of every function in `source`, out of the warm scores where they
    /// hold.
    fn file_complexity(&self, source: &str) -> Result<Vec<FunctionComplexity>>;
}
