//! The values an analysis answers with and narrates.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// A step in a capture worth surfacing.
///
/// The library itself never prints. Callers decide whether and how to render
/// these, so a capture stays usable from a TUI, where stray stdout would
/// corrupt the display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureProgress<'a> {
    /// The instrumented build has begun. The longest silent phase, and the one
    /// most easily mistaken for a hang.
    BuildStarted,
    /// Something about the tests the capture does not run, or runs outside their build system's sandbox.
    /// Said once each: after the build, or when the harness that ignores a test is listed.
    Notice { message: &'a str },
    /// The build produced this many runnable libtest harnesses.
    BuildFinished { harnesses: usize },
    /// A harness's tests have been enumerated and are about to run.
    HarnessStarted {
        index: usize,
        total: usize,
        spec: &'a str,
        tests: usize,
    },
    /// One test ran and its per-test artifacts were written.
    TestCaptured {
        index: usize,
        total: usize,
        name: &'a str,
        status: &'a str,
    },
    /// The denominator has been written and the capture is complete.
    Finished { tests: usize, files: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub signature_size: usize,
    pub tests: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubsetRelation {
    pub subset: String,
    pub superset: String,
    pub subset_size: usize,
    pub superset_size: usize,
    pub ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateAnalysis {
    pub identical: Vec<DuplicateGroup>,
    pub subsets: Vec<SubsetRelation>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FunctionComplexity {
    pub name: String,
    pub line: u32,
    pub complexity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunctionMetric {
    pub file: String,
    pub name: String,
    pub line: u32,
    pub complexity: u32,
    pub covered: bool,
    pub crap: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct JoinResult {
    pub functions: Vec<FunctionMetric>,
    pub join_rate: f64,
    pub unmatched_functions: usize,
}

/// Where the coverage report writes its leaderboard, so a caller can say where to look for it
/// without re-deriving the name.
#[must_use]
pub fn report_path(coverage_dir: &Path) -> std::path::PathBuf {
    coverage_dir.join("report.html")
}
