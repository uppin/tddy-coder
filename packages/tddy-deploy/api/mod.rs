//! The interface of `tddy-deploy`: deployment profiles and the port that stores them
//! (`#remote-deploy` 2/8).
//!
//! A **deployment profile** is owned by the daemon that runs it and kept as one YAML file under its
//! data dir. It is a host-scoped action manifest: a runner, a command templated from its inputs
//! (`{{input.<name>}}`), the directory it runs in and transferred inputs land in, an environment
//! that stays on the host, a JSON Schema for the run's input, and an optional JSON Schema for the
//! output the runner reports once started. Only the operator authors profiles, through the UI or
//! the file on the host; agents never do.
//!
//! Two schema keywords are read by later nodes and validated on write here:
//! [`TRANSFER_KEYWORD`] on a string input (a session-side file or directory moved into
//! `target_dir` before the run) and [`ROUTE_KEYWORD`] on an integer input (a port on the session's
//! host proxied to the profile's host).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profile-store.md

use std::collections::BTreeMap;
use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The input-schema keyword marking a string input as a path to transfer: `file` or `directory`.
pub const TRANSFER_KEYWORD: &str = "x-tddy-transfer";
/// The input-schema keyword marking an integer input as a session-host port to route.
pub const ROUTE_KEYWORD: &str = "x-tddy-route";
/// The environment variable naming the file a runner writes its startup output to.
pub const OUTPUT_ENV: &str = "TDDY_DEPLOY_OUTPUT";

/// How a profile's command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Runner {
    /// Runs to exit; its output is read when it exits.
    Script,
    /// Keeps running until stopped; it counts as started once it writes its output.
    Service,
}

/// One deployment profile, as its YAML file holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployProfile {
    /// `[a-z0-9-]{1,64}`; the file is `<id>.yaml`.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    pub runner: Runner,
    /// argv; an item may hold `{{input.<name>}}` placeholders, each rendered as part of that one
    /// item.
    pub command: Vec<String>,
    /// Where the command runs and transferred inputs land. A leading `~/` is the OS user's home.
    pub target_dir: String,
    /// Set for the command; stays on this host, never shown to an agent.
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    /// JSON Schema of the run's arguments.
    pub input_schema: Value,
    /// JSON Schema of the startup output, when the runner reports one.
    #[serde(default)]
    pub output_schema: Option<Value>,
}

/// A profile file that is not a valid profile, listed with the reason instead of being dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidProfile {
    /// The file's stem.
    pub id: String,
    pub reason: String,
}

/// One entry of a listing.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileEntry {
    Valid(DeployProfile),
    Invalid(InvalidProfile),
}

/// Why a profile was refused or could not be read.
#[derive(Debug)]
pub enum ProfileError {
    /// The profile breaks a rule; `field` names where (`id`, `command`, `input_schema`, …).
    Invalid {
        field: String,
        reason: String,
    },
    /// No profile has this id.
    NotFound(String),
    Io(io::Error),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            ProfileError::NotFound(id) => write!(f, "no deployment profile `{id}`"),
            ProfileError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<io::Error> for ProfileError {
    fn from(error: io::Error) -> Self {
        ProfileError::Io(error)
    }
}

/// The profiles this daemon owns. The file is the source of truth: a store reads the directory on
/// every call, so a file the operator edits by hand is seen on the next one.
pub trait ProfileStore: Send + Sync {
    /// Every profile file, valid or not, ordered by id.
    fn list(&self) -> io::Result<Vec<ProfileEntry>>;

    /// One valid profile.
    fn get(&self, id: &str) -> Result<DeployProfile, ProfileError>;

    /// Validate and write `profile`, replacing the one with its id.
    fn put(&self, profile: DeployProfile) -> Result<(), ProfileError>;

    /// Remove the profile's file. `Ok(false)` when there was none.
    fn delete(&self, id: &str) -> Result<bool, ProfileError>;
}

/// One deployment profile a session may use (`#remote-deploy` 4/8): the profile `profile_id` on
/// the host `daemon_instance_id`, and the grant that host issued for it, which an unassignment
/// revokes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionProfileRef {
    pub daemon_instance_id: String,
    pub profile_id: String,
    pub grant_id: String,
}

/// Which profiles each session on this host may use. Kept on the **session's** host; the
/// profiles themselves, and their grants, live on the hosts that own them.
pub trait AssignmentStore: Send + Sync {
    /// The session's assignments, in the order they were set. Empty for a session with none.
    fn assignments(&self, session_id: &str) -> io::Result<Vec<SessionProfileRef>>;

    /// Replace the session's assignments with `refs`. An empty list removes the session's record.
    /// A `session_id` that is not a plain name (`[A-Za-z0-9_-]{1,128}`) is `InvalidInput`.
    fn set(&self, session_id: &str, refs: Vec<SessionProfileRef>) -> io::Result<()>;
}
