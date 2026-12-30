//! The supervisor's errors: the one a caller sees across the privileged boundary, which is in the
//! interface (`tddy-supervisor/api`), and the configuration one, which is the supervisor's own.

use std::fmt;

pub(crate) use tddy_supervisor_api::api::error::SupervisorError;

/// Failure to load or validate the root-owned supervisor configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ConfigError {}
