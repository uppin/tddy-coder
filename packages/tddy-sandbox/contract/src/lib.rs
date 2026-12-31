//! The sandbox's host-effect ports' contract: what a caller that assembles or drives a jail needs
//! from the host, named here so a deep module reaches it without depending on the crate that
//! implements it. Each trait is implemented by `tddy-sandbox`'s implementation (`SandboxEffects`)
//! and injected by a wiring crate (`tddy-daemon`, `tddy-sandbox-app`); a caller takes the trait,
//! never the implementation. A test declares its own over the same port
//! ([`tddy-sandbox-testing`](../../testing)).
//!
//! The values a jail is planned with are here too: the plan and its builder ([`builder`]), the egress
//! policy ([`network`]) and the error ([`error`]). They do no I/O.

pub mod builder;
pub mod error;
pub mod network;
pub mod ports;

use std::path::PathBuf;

/// A file to copy into the writable jail tree before spawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopySpec {
    pub src: PathBuf,
    pub dest: PathBuf,
    /// Skip silently when `src` is missing instead of failing.
    pub optional: bool,
    /// chmod the destination after copying.
    pub mode: Option<u32>,
}

/// A symlink to create inside the jail tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymlinkSpec {
    pub link: PathBuf,
    pub target: PathBuf,
}

/// A secret delivered out-of-band: written to a `0600` file under scratch and set on the inner
/// child only — never placed in the broad env list or `sandbox-exec` argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretSpec {
    pub env_name: String,
    pub source: SecretSource,
}

/// Where a secret's value comes from.
#[derive(Clone, PartialEq, Eq)]
pub enum SecretSource {
    /// A literal value supplied by the caller.
    Value(String),
    /// A host file whose contents are the secret.
    HostFile(PathBuf),
}

/// A plan is logged and compared in tests, so a literal secret never reaches a `Debug` line: only
/// the fact that one is held does.
impl std::fmt::Debug for SecretSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Value(_) => f.write_str("Value(<redacted>)"),
            Self::HostFile(path) => f.debug_tuple("HostFile").field(path).finish(),
        }
    }
}
