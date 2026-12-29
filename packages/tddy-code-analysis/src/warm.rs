//! [`CodeAnalysis`] over this crate, for a process that analyses the same tree more than once.

use std::path::Path;
use std::sync::Arc;

use tddy_code_analysis_api::api::{
    CaptureProgress, CodeAnalysis, DuplicateAnalysis, FunctionComplexity, JoinResult, Result,
};

use crate::complexity_cache::{cached_file_complexity, InMemoryComplexityCache};
use crate::coverage::capture_coverage_on;
use crate::report::{generate_duplicate_tests_report_on, generate_report_on};

/// The analyses run through `fs`, with complexity scores kept against the hash of the source that
/// produced them.
pub struct WarmCodeAnalysis {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    scores: InMemoryComplexityCache,
}

impl WarmCodeAnalysis {
    /// An analysis with no score kept yet.
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self {
            fs,
            scores: InMemoryComplexityCache::default(),
        }
    }
}

impl CodeAnalysis for WarmCodeAnalysis {
    fn capture_coverage(
        &self,
        crate_path: &Path,
        coverage_dir: &Path,
        cancelled: &dyn Fn() -> bool,
        progress: &mut dyn FnMut(CaptureProgress<'_>),
    ) -> Result<()> {
        capture_coverage_on(&*self.fs, crate_path, coverage_dir, cancelled, progress)
    }

    fn generate_report(&self, coverage_dir: &Path, crate_root: &Path) -> Result<JoinResult> {
        generate_report_on(&*self.fs, coverage_dir, crate_root, &self.scores)
    }

    fn generate_duplicate_tests_report(
        &self,
        coverage_dir: &Path,
        out_dir: &Path,
        min_signature: usize,
        subset_ratio: f64,
        include_test_sources: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<DuplicateAnalysis> {
        generate_duplicate_tests_report_on(
            &*self.fs,
            coverage_dir,
            out_dir,
            min_signature,
            subset_ratio,
            include_test_sources,
            cancelled,
        )
    }

    fn file_complexity(&self, source: &str) -> Result<Vec<FunctionComplexity>> {
        cached_file_complexity(&self.scores, source)
    }
}
