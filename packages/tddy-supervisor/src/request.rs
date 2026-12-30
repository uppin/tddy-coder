//! The requests and replies of the privileged surface that only the supervisor's own side names:
//! cgroup scopes and sandbox jails. The spawns a caller asks for are in the interface
//! (`tddy-supervisor/api`), and are named here so the crate reaches every request by one path.
//!
//! Every request names *what* the caller wants, never *how* to get it. There is no field for a
//! uid, a cgroup path, or a mount flag — those are resolved by the supervisor against its
//! root-owned policy, so a compromised daemon cannot widen its own grant by lying.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub(crate) use tddy_supervisor_api::api::request::{
    SessionState, SessionStatus, SpawnPtyRequest, SpawnRelayedRequest, SpawnSessionRequest,
    SpawnedProcess,
};

/// Create a cgroup v2 scope inside the subtree the supervisor owns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateScopeRequest {
    pub name: String,
    #[serde(default)]
    pub limits: RequestedLimits,
}

/// Limits a caller asks for. Each is clamped down to the matching `CgroupPolicy` ceiling; a
/// request can never raise a ceiling, only stay under it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestedLimits {
    #[serde(default)]
    pub memory_max: Option<u64>,
    /// `"<quota_us> <period_us>"`.
    #[serde(default)]
    pub cpu_max: Option<String>,
    #[serde(default)]
    pub pids_max: Option<u64>,
}

/// A scope that exists on the host, with the limits that were actually written to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeHandle {
    pub name: String,
    /// Absolute path of the scope directory.
    pub path: PathBuf,
    pub applied: AppliedLimits,
}

/// Limits as resolved against policy — what the kernel was told, not what was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedLimits {
    pub memory_max: Option<u64>,
    pub cpu_max: Option<String>,
    pub pids_max: Option<u64>,
}

/// Spawn a jailed sandbox session as another OS user.
///
/// Distinct from [`SpawnSessionRequest`] in exactly two ways: the child is jailed, and it is placed
/// in a scope. Everything else — the allowlisted user, the allowlisted tool — is the same contract.
///
/// The session's control channel is **not** here. The caller passes the runner a `--grpc-uds` path
/// in `args` and dials it once the child is up, following the precedent set by
/// `SpawnRequest::host_session_socket`: a path crosses a process boundary, a file descriptor does
/// not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnSandboxRequest {
    /// Must be mapped in `users.yaml`.
    pub os_user: String,
    /// Must resolve under `SpawnPolicy::exec_roots`.
    pub tool_path: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// Existing scope the child joins while it is still privileged.
    #[serde(default)]
    pub scope: Option<String>,
    /// Bind mounts to establish inside the jail. Every source must fall under a policy-declared
    /// `allowed_mount_roots` entry.
    #[serde(default)]
    pub mounts: Vec<SandboxMount>,
    /// Give the jail its own network namespace with only loopback up.
    #[serde(default)]
    pub isolate_network: bool,
}

/// One bind mount a caller asks for inside a jail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxMount {
    pub source: PathBuf,
    pub target: PathBuf,
    #[serde(default)]
    pub readonly: bool,
}
