//! The interface of `tddy-code-analysis`: what an analysis answers with, how it refuses, and the
//! port a host runs one through.

pub mod error;
pub mod port;
pub mod values;

pub use error::{AnalysisError, Result};
pub use port::CodeAnalysis;
pub use values::{
    report_path, CaptureProgress, DuplicateAnalysis, DuplicateGroup, FunctionComplexity,
    FunctionMetric, JoinResult, SubsetRelation,
};
