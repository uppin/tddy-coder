//! Rust code analysis: cyclomatic complexity, CRAP scoring, coverage capture, reports.

// The interface: the `tddy_code_analysis_api` crate, built from the `api/` directory beside this file.
pub use tddy_code_analysis_api::api;

pub mod analyze_cli;
pub mod cancellation;
pub mod capture_notes;
pub mod complexity;
pub mod complexity_cache;
pub mod coverage;
pub mod crap;
pub mod duplicate_tests;
pub mod error;
pub mod harness_source;
pub mod report;
pub mod warm;

pub use cancellation::never_cancelled;
pub use error::{AnalysisError, Result};
pub use warm::WarmCodeAnalysis;
