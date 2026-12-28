//! The interface of `tddy-sandbox`: the plan and spec values a caller assembles a jail from
//! ([`builder`]), the egress policy its shim enforces ([`network`]), the error the operations
//! report, and the log names of the jail's diagnostics. Holds values and pure rules only — no I/O,
//! no spawn, no deep-module edge.
//!
//! The pure rules below these values (context matching, manifests, links, the preamble, the read
//! baseline, the egress-log path, the session id, and the child-process handle) are the library
//! `tddy-sandbox-rules`, re-exported here so a caller that may not depend on the implementation
//! reaches everything from one crate.

pub mod builder;
pub mod error;
pub mod network;
pub mod ports;

pub use crate::api::builder::{
    CgroupConfig, CopySpec, EnvSpec, MachPolicy, MountSpec, NetworkSpec, PolicySpec,
    ResourceLimits, SandboxBuilder, SandboxPlan, SandboxSpec, SecretSource, SecretSpec,
    SymlinkSpec,
};
pub use crate::api::error::SandboxError;
pub use crate::api::network::{EgressPolicy, EgressPolicyArgError, HostPattern};
pub use crate::api::ports::{
    ContextDirBuilder, ContextTree, ExecReadProbe, PlanMaterializer, SandboxPorts,
};

// The pure rules and the child-process handle: the library below this interface.
pub use tddy_sandbox_rules::*;

/// stderr captured from the `sandbox-exec` wrapper process.
pub const SANDBOX_EXEC_STDERR_LOG: &str = "sandbox-exec.stderr.log";
/// stdout captured from the `sandbox-exec` wrapper process.
pub const SANDBOX_EXEC_STDOUT_LOG: &str = "sandbox-exec.stdout.log";
/// Structured log from `tddy-tools sandbox-runner` inside the jail.
pub const SANDBOX_RUNNER_LOG: &str = "sandbox-runner.log";
/// Written when sandbox-runner exits with an error (message body is the failure reason).
pub const SANDBOX_RUNNER_FAILURE: &str = "sandbox-runner.failure";
/// JSON manifest written at spawn time (profile path, argv, pid, log paths).
pub const SANDBOX_SPAWN_MANIFEST: &str = "sandbox-spawn.json";
