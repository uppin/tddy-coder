//! A [`CodeAnalysis`] for the hosts whose tests ask for no analysis.

use std::path::Path;

use tddy_code_analysis_api::api::{
    CaptureProgress, CodeAnalysis, DuplicateAnalysis, FunctionComplexity, JoinResult, Result,
};

pub struct NoAnalysis;

impl CodeAnalysis for NoAnalysis {
    fn capture_coverage(
        &self,
        _crate_path: &Path,
        _coverage_dir: &Path,
        _cancelled: &dyn Fn() -> bool,
        _progress: &mut dyn FnMut(CaptureProgress<'_>),
    ) -> Result<()> {
        unreachable!("this test asks for no analysis")
    }

    fn generate_report(&self, _coverage_dir: &Path, _crate_root: &Path) -> Result<JoinResult> {
        unreachable!("this test asks for no analysis")
    }

    fn generate_duplicate_tests_report(
        &self,
        _coverage_dir: &Path,
        _out_dir: &Path,
        _min_signature: usize,
        _subset_ratio: f64,
        _include_test_sources: bool,
        _cancelled: &dyn Fn() -> bool,
    ) -> Result<DuplicateAnalysis> {
        unreachable!("this test asks for no analysis")
    }

    fn file_complexity(&self, _source: &str) -> Result<Vec<FunctionComplexity>> {
        unreachable!("this test asks for no analysis")
    }
}
