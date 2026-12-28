//! Explicit, cross-platform sandbox builder.
//!
//! [`SandboxBuilder`] assembles a [`SandboxPlan`] — an explicit, auditable description of
//! everything a jailed process is allowed to touch: which paths it may read (and exec), which
//! files are copied in, which symlinks exist, the environment, secrets, policies, network rules,
//! and resource limits. **Nothing is read, copied, symlinked, or exposed unless a caller names
//! it** — `build()` adds no implicit defaults and runs no filesystem/subprocess detection (that
//! lives in opt-in helpers callers may invoke and pass in explicitly).
//!
//! The plan is consumed by both platform backends: `tddy-sandbox-darwin` renders it to an SBPL
//! profile, `tddy-sandbox-cgroups` renders it to read-only bind-mounts + cgroup limits.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::api::error::SandboxError;

// The read-grant vocabulary is the rules library's, shared down; re-exported here so the
// `tddy_sandbox::builder::ReadSpec` path a caller had keeps working.
pub use tddy_sandbox_rules::{ReadKind, ReadReason, ReadSpec};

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

/// A host directory made available inside the jail (e.g. the project repo). On macOS the path is
/// granted read — and write when `writable` — at its real location (Seatbelt has no path remap, so
/// `jail` is ignored there). On Linux it is bind-mounted read-only (or read-write when `writable`),
/// optionally remapped to `jail`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountSpec {
    pub host: PathBuf,
    pub jail: Option<PathBuf>,
    pub writable: bool,
}

impl MountSpec {
    /// A read-only mount of `host` at its real path.
    pub fn read_only(host: impl Into<PathBuf>) -> Self {
        Self {
            host: host.into(),
            jail: None,
            writable: false,
        }
    }

    /// A read-write mount of `host` at its real path.
    pub fn read_write(host: impl Into<PathBuf>) -> Self {
        Self {
            host: host.into(),
            jail: None,
            writable: true,
        }
    }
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

/// Environment for the inner process: a plain var map plus out-of-band secrets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvSpec {
    pub vars: BTreeMap<String, String>,
    pub secrets: Vec<SecretSpec>,
}

/// mach-lookup policy (macOS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachPolicy {
    All,
    Names(Vec<String>),
}

/// Non-file allows (macOS-centric; Linux ignores the macOS-only knobs).
#[derive(Debug, Clone)]
pub struct PolicySpec {
    pub allow_dynamic_code_generation: bool,
    pub allow_process_fork: bool,
    pub mach_lookup: MachPolicy,
    pub sysctl_read: bool,
    pub pseudo_tty: bool,
    /// Paths granted `process-exec*` (macOS).
    pub exec_paths: Vec<PathBuf>,
}

impl Default for PolicySpec {
    fn default() -> Self {
        Self {
            allow_dynamic_code_generation: false,
            allow_process_fork: false,
            mach_lookup: MachPolicy::Names(vec![]),
            sysctl_read: false,
            pseudo_tty: false,
            exec_paths: vec![],
        }
    }
}

/// Loopback network policy.
#[derive(Debug, Clone, Default)]
pub struct NetworkSpec {
    /// Loopback TCP ports the jail may bind and connect to (gRPC + egress shim).
    pub loopback_allow_ports: Vec<u16>,
    /// Allow inbound on ephemeral loopback ports (Claude OAuth callback server).
    pub allow_oauth_inbound: bool,
    /// Which hosts the jail may reach through its egress shim and host relay (`#agent-tools 3/12`).
    /// A plan lowered from tools carries the union of their declarations; a recipe-built agent jail
    /// carries [`EgressPolicy::Any`], today's behaviour, until its own node declares hosts.
    pub egress: crate::api::network::EgressPolicy,
}

/// cgroup v2 / resource limits (Linux).
#[derive(Debug, Clone, Default)]
pub struct ResourceLimits {
    pub memory_max: Option<u64>,
    pub cpu_max: Option<String>,
    pub pids_max: Option<u64>,
}

/// cgroup v2 delegation parameters for the Linux cgroups backend. All fields are optional so the
/// backend can derive sensible defaults at runtime (deriving the delegated base from
/// `/proc/self/cgroup`, controllers `memory cpu pids`, supervisor leaf `supervisor`). The macOS and
/// QEMU backends ignore this. Sourced from daemon config so nothing is hardcoded in the crate.
#[derive(Debug, Clone, Default)]
pub struct CgroupConfig {
    /// Explicit delegated cgroup base directory. When set, skips `/proc/self/cgroup` derivation.
    pub base_override: Option<PathBuf>,
    /// cgroup v2 unified mount root. Defaults to `/sys/fs/cgroup` when unset.
    pub mount_root: Option<PathBuf>,
    /// Controllers to enable in the base's `cgroup.subtree_control`. Empty means `[memory, cpu, pids]`.
    pub controllers: Vec<String>,
    /// Leaf cgroup the daemon relocates its own process into. Defaults to `supervisor` when unset.
    pub supervisor_leaf: Option<String>,
}

/// The fully-explicit jail description both backends consume. Wraps the legacy [`SandboxSpec`]
/// (composition) so spec-only code keeps working; the typed allow-lists are additive.
#[derive(Debug, Clone)]
pub struct SandboxPlan {
    pub spec: SandboxSpec,
    pub reads: Vec<ReadSpec>,
    pub mounts: Vec<MountSpec>,
    pub copies: Vec<CopySpec>,
    pub symlinks: Vec<SymlinkSpec>,
    pub env: EnvSpec,
    pub policy: PolicySpec,
    pub network: NetworkSpec,
    pub limits: ResourceLimits,
    /// Optional stdin bytes fed to the confined child after spawn.
    pub stdin: Option<Vec<u8>>,
    /// cgroup v2 delegation parameters (Linux backend only; ignored elsewhere).
    pub cgroup: CgroupConfig,
    /// The directory inside the writable tree that holds the confined process's guidance files, and
    /// that the jail must keep read-only to it (`#agent-tools 10/12`). `None` for a plan with nothing
    /// to protect.
    ///
    /// The backends read the carve-out from here instead of sniffing `--context-dir` out of
    /// [`SandboxSpec::command`], so a jail no longer has to run `tddy-sandbox-runner` to get one.
    // TODO(jail-agnostic): the cgroups backend carries the field but adds no read-only bind for it
    // (docs/dev/todo/2026-11-03-cgroups-has-no-context-dir-carve-out.md).
    pub context_dir: Option<PathBuf>,
    /// The confined process speaks RPC over its stdin/stdout, so both are piped back to the caller
    /// instead of stdout going to the egress log (`#agent-tools 10/12`).
    pub stdio: bool,
}

/// Assembles a [`SandboxPlan`] from explicit, caller-supplied grants.
#[derive(Debug, Clone)]
pub struct SandboxBuilder {
    project_root: PathBuf,
    scratch_dir: PathBuf,
    egress_dir: PathBuf,
    command: Vec<String>,
    profile_path: Option<PathBuf>,
    ipc_socket: Option<PathBuf>,
    reads: Vec<ReadSpec>,
    mounts: Vec<MountSpec>,
    copies: Vec<CopySpec>,
    symlinks: Vec<SymlinkSpec>,
    env: BTreeMap<String, String>,
    secrets: Vec<SecretSpec>,
    policy: PolicySpec,
    network: NetworkSpec,
    limits: ResourceLimits,
    cwd: Option<PathBuf>,
    stdin: Option<Vec<u8>>,
    context_dir: Option<PathBuf>,
    stdio: bool,
}

impl SandboxBuilder {
    /// Start an empty plan: no reads, copies, symlinks, env, or policy unless the caller adds them.
    pub fn new(
        project_root: impl Into<PathBuf>,
        scratch_dir: impl Into<PathBuf>,
        egress_dir: impl Into<PathBuf>,
        command: Vec<String>,
    ) -> Self {
        Self {
            project_root: project_root.into(),
            scratch_dir: scratch_dir.into(),
            egress_dir: egress_dir.into(),
            command,
            profile_path: None,
            ipc_socket: None,
            reads: vec![],
            mounts: vec![],
            copies: vec![],
            symlinks: vec![],
            env: BTreeMap::new(),
            secrets: vec![],
            policy: PolicySpec::default(),
            network: NetworkSpec::default(),
            limits: ResourceLimits::default(),
            cwd: None,
            stdin: None,
            context_dir: None,
            stdio: false,
        }
    }

    /// The directory the jail keeps read-only to the confined process — [`SandboxPlan::context_dir`].
    pub fn context_dir(mut self, context_dir: Option<PathBuf>) -> Self {
        self.context_dir = context_dir;
        self
    }

    /// Pipe the confined process's stdin/stdout back to the caller — [`SandboxPlan::stdio`].
    pub fn stdio(mut self, stdio: bool) -> Self {
        self.stdio = stdio;
        self
    }

    pub fn stdin(mut self, stdin: Option<Vec<u8>>) -> Self {
        self.stdin = stdin;
        self
    }

    pub fn cwd(mut self, cwd: Option<PathBuf>) -> Self {
        self.cwd = cwd;
        self
    }

    pub fn profile_path(mut self, p: impl Into<PathBuf>) -> Self {
        self.profile_path = Some(p.into());
        self
    }

    pub fn ipc_socket(mut self, p: Option<PathBuf>) -> Self {
        self.ipc_socket = p;
        self
    }

    pub fn read(mut self, r: ReadSpec) -> Self {
        self.reads.push(r);
        self
    }

    pub fn reads(mut self, r: Vec<ReadSpec>) -> Self {
        self.reads.extend(r);
        self
    }

    pub fn mount(mut self, m: MountSpec) -> Self {
        self.mounts.push(m);
        self
    }

    pub fn mounts(mut self, m: Vec<MountSpec>) -> Self {
        self.mounts.extend(m);
        self
    }

    pub fn copy(mut self, c: CopySpec) -> Self {
        self.copies.push(c);
        self
    }

    pub fn copies(mut self, c: Vec<CopySpec>) -> Self {
        self.copies.extend(c);
        self
    }

    pub fn symlink(mut self, s: SymlinkSpec) -> Self {
        self.symlinks.push(s);
        self
    }

    pub fn env_map(mut self, vars: BTreeMap<String, String>) -> Self {
        self.env = vars;
        self
    }

    pub fn secret(mut self, env_name: impl Into<String>, source: SecretSource) -> Self {
        self.secrets.push(SecretSpec {
            env_name: env_name.into(),
            source,
        });
        self
    }

    pub fn policy(mut self, p: PolicySpec) -> Self {
        self.policy = p;
        self
    }

    pub fn network(mut self, n: NetworkSpec) -> Self {
        self.network = n;
        self
    }

    pub fn limits(mut self, l: ResourceLimits) -> Self {
        self.limits = l;
        self
    }

    /// Assemble the plan. Pure: no filesystem access, no subprocess detection. Dedups reads by
    /// `(host, kind)`, drops reads shadowed by an enclosing subpath, validates that copy
    /// destinations and symlink links are inside the writable jail tree, computes per-secret
    /// scratch file paths, and mirrors `Subpath` reads into `spec.allow_read_paths`.
    pub fn build(self) -> Result<SandboxPlan, SandboxError> {
        let SandboxBuilder {
            project_root,
            scratch_dir,
            egress_dir,
            command,
            profile_path,
            ipc_socket,
            reads,
            mounts,
            copies,
            symlinks,
            env,
            secrets,
            policy,
            network,
            limits,
            cwd,
            stdin,
            context_dir,
            stdio,
        } = self;

        // Dedup reads by (host, kind), preserving first-seen order.
        let mut seen: std::collections::HashSet<(PathBuf, ReadKind)> =
            std::collections::HashSet::new();
        let mut deduped: Vec<ReadSpec> = Vec::new();
        for r in reads {
            if seen.insert((r.host.clone(), r.kind.clone())) {
                deduped.push(r);
            }
        }

        // An empty host would render as `(subpath "")` / `(literal "")`: macOS `sandbox-exec`
        // rejects it, and as an enclosing subpath it starts-with (shadows) every other read below.
        // Never let one through. Regex grants carry a placeholder host ("/") and are exempt.
        deduped.retain(|r| matches!(r.kind, ReadKind::Regex(_)) || !r.host.as_os_str().is_empty());

        // Drop reads fully contained by an enclosing `Subpath` grant (regex grants never shadow and
        // are never shadowed — their `host` is a placeholder).
        let enclosing: Vec<PathBuf> = deduped
            .iter()
            .filter(|r| r.kind == ReadKind::Subpath)
            .map(|r| r.host.clone())
            .collect();
        let reads: Vec<ReadSpec> = deduped
            .into_iter()
            .filter(|r| {
                if matches!(r.kind, ReadKind::Regex(_)) {
                    return true;
                }
                !enclosing
                    .iter()
                    .any(|h| h != &r.host && r.host.starts_with(h))
            })
            .collect();

        // Copy destinations and symlink links must stay inside the writable jail tree.
        for c in &copies {
            if !is_inside(&c.dest, &project_root, &scratch_dir, &egress_dir) {
                return Err(SandboxError::InvalidSpec(format!(
                    "copy destination {} is outside the writable jail tree",
                    c.dest.display()
                )));
            }
        }
        for s in &symlinks {
            if !is_inside(&s.link, &project_root, &scratch_dir, &egress_dir) {
                return Err(SandboxError::InvalidSpec(format!(
                    "symlink link {} is outside the writable jail tree",
                    s.link.display()
                )));
            }
        }

        // Mounted host directories are granted at absolute paths (Seatbelt and bind mounts both
        // require them).
        for m in &mounts {
            if !m.host.is_absolute() {
                return Err(SandboxError::InvalidSpec(format!(
                    "mount host {} must be absolute",
                    m.host.display()
                )));
            }
        }

        // Each secret is delivered via a `0600` scratch file referenced by `TDDY_SECRET_<NAME>`; the
        // value itself never enters the env var map (only the file path does).
        let mut vars = env;
        for sec in &secrets {
            let (name, path) = secret_file_var(&scratch_dir, &sec.env_name);
            vars.insert(name, path);
        }

        let allow_read_paths: Vec<PathBuf> = reads
            .iter()
            .filter(|r| r.kind == ReadKind::Subpath)
            .map(|r| r.host.clone())
            .collect();

        let profile_path = profile_path.unwrap_or_else(|| project_root.join("profile.sb"));

        let spec = SandboxSpec {
            project_root,
            scratch_dir,
            egress_dir,
            allow_read_paths,
            command,
            env: vars.clone(),
            profile_path,
            loopback_allow_ports: network.loopback_allow_ports.clone(),
            ipc_socket,
            cwd,
        };
        spec.validate()?;

        Ok(SandboxPlan {
            spec,
            reads,
            mounts,
            copies,
            symlinks,
            env: EnvSpec { vars, secrets },
            policy,
            network,
            limits,
            stdin,
            cgroup: CgroupConfig::default(),
            context_dir,
            stdio,
        })
    }
}

/// The env var that names `env_name`'s scratch secret file, and that file's path.
fn secret_file_var(scratch_dir: &std::path::Path, env_name: &str) -> (String, String) {
    let path = scratch_dir.join(".secrets").join(env_name);
    (
        format!("TDDY_SECRET_{env_name}"),
        path.to_string_lossy().into_owned(),
    )
}

impl SandboxPlan {
    /// Deliver `secret` out of band, as [`SandboxBuilder::secret`] does: a `0600` scratch file the
    /// runner resolves into `secret.env_name` on the confined child alone, referenced by
    /// `TDDY_SECRET_<NAME>`. For a plan that was assembled before its secrets were known (one whose
    /// secrets come from a tool's own definition).
    pub fn add_secret(&mut self, secret: SecretSpec) {
        let (name, path) = secret_file_var(&self.spec.scratch_dir, &secret.env_name);
        self.env.vars.insert(name.clone(), path.clone());
        self.spec.env.insert(name, path);
        self.env.secrets.push(secret);
    }
}

/// Whether `path` lies within any of the writable jail roots.
fn is_inside(
    path: &std::path::Path,
    project_root: &std::path::Path,
    scratch_dir: &std::path::Path,
    egress_dir: &std::path::Path,
) -> bool {
    path.starts_with(project_root) || path.starts_with(scratch_dir) || path.starts_with(egress_dir)
}

/// Specification for spawning a confined process.
#[derive(Debug, Clone)]
pub struct SandboxSpec {
    /// Root of the sandbox project tree (writable).
    pub project_root: PathBuf,
    /// Scratch directory inside the project (HOME/TMPDIR redirected here).
    pub scratch_dir: PathBuf,
    /// Egress/output directory (writable).
    pub egress_dir: PathBuf,
    /// Additional paths allowed for read-only access (toolchains).
    pub allow_read_paths: Vec<PathBuf>,
    /// Command and arguments to run inside the sandbox.
    pub command: Vec<String>,
    /// Environment variables for the inner process (clean env recommended).
    pub env: BTreeMap<String, String>,
    /// Path where the rendered SBPL profile is written (darwin only).
    pub profile_path: PathBuf,
    /// Loopback TCP ports the confined process may bind and connect to (not external egress).
    pub loopback_allow_ports: Vec<u16>,
    /// Optional short, canonical path for the in-jail tool-IPC AF_UNIX socket, granted an
    /// explicit read+write allow. Kept separate from the (deep) session tree because macOS
    /// caps `sockaddr_un.sun_path` at `SUN_LEN` (104 bytes); a socket under the canonical
    /// session dir overflows it. `None` falls back to the project tree's allows.
    pub ipc_socket: Option<PathBuf>,
    /// Working directory for the confined process. Defaults to [`project_root`](Self::project_root).
    pub cwd: Option<PathBuf>,
}

impl SandboxSpec {
    /// Pick a short, canonical AF_UNIX socket path that fits within `SUN_LEN` (104 bytes on
    /// macOS), regardless of how deep the session directory is. Lives under the per-user temp
    /// the `temp_dir_lookup` answers with, under a short session-derived name.
    ///
    /// Pure: the lookup — not this function — resolves the directory, canonicalizing the process's
    /// temp through the filesystem port it holds. The implementation's `short_ipc_socket_path_on`
    /// is that lookup for a caller with a port.
    pub fn short_ipc_socket_path(
        temp_dir_lookup: impl FnOnce() -> PathBuf,
        session_id: &str,
    ) -> PathBuf {
        // FNV-1a 64 of the whole id: the first characters of a UUIDv7 are its millisecond
        // timestamp, which two sessions can share, and no hashing crate is needed for this.
        let hash = session_id
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            });
        temp_dir_lookup().join(format!("tddy-{hash:016x}-{}.sock", std::process::id()))
    }
}

impl SandboxSpec {
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.command.is_empty() {
            return Err(SandboxError::InvalidSpec(
                "command must not be empty".to_string(),
            ));
        }
        if !self.project_root.is_absolute() {
            return Err(SandboxError::InvalidSpec(
                "project_root must be absolute".to_string(),
            ));
        }
        if let Some(ref cwd) = self.cwd {
            if !cwd.is_absolute() {
                return Err(SandboxError::InvalidSpec(
                    "cwd must be absolute".to_string(),
                ));
            }
        }
        Ok(())
    }
}
