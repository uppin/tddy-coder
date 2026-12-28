//! Which hosts a jail may reach — the egress policy its shim and its host relay both enforce.
//!
//! PRD: `docs/ft/coder/sandbox-builder.md` § Tool egress (`#agent-tools 3/12`).
//!
//! This crate knows nothing of tools: a policy arrives already lowered (`tddy-sandbox-recipes`'
//! `lower_network` takes the union of a tool set's declarations). What lives here is the policy's
//! shape, the one matching rule ([`EgressPolicy::admits`]) and the policy's spelling on the
//! runner's command line ([`EgressPolicy::to_runner_arg`] / [`EgressPolicy::from_runner_arg`]),
//! because the runner and the host relay must decide a host the same way.

use std::fmt;

/// One host a jail may reach: `host:port`, or `*.domain:port` for every subdomain of `domain`
/// (never `domain` itself). The host is lowercase; the port is always explicit here — the
/// `443` default is applied where a tool file is read, not at match time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPattern {
    pub host: String,
    pub port: u16,
}

impl HostPattern {
    pub fn new(host: impl Into<String>, port: u16) -> Self {
        Self {
            host: host.into(),
            port,
        }
    }

    /// Whether a `CONNECT host:port` falls under this pattern. Hosts compare case-insensitively;
    /// `*.example.com` matches `api.example.com` and `a.b.example.com`, never `example.com`; an
    /// IPv4 literal matches only itself.
    pub fn matches(&self, host: &str, port: u16) -> bool {
        if port != self.port {
            return false;
        }
        match self.host.strip_prefix("*.") {
            Some(domain) => is_subdomain_of(host, domain),
            None => host.eq_ignore_ascii_case(&self.host),
        }
    }
}

/// Whether `host` is a subdomain of `domain` at any depth: it ends in `.domain` with at least one
/// label before that dot. The apex is not its own subdomain, and an empty domain has no subdomains.
fn is_subdomain_of(host: &str, domain: &str) -> bool {
    let Some(dot) = host.len().checked_sub(domain.len() + 1) else {
        return false;
    };
    !domain.is_empty()
        && dot > 0
        && host.get(dot..).is_some_and(|suffix| {
            suffix
                .strip_prefix('.')
                .is_some_and(|rest| rest.eq_ignore_ascii_case(domain))
        })
}

/// One `host:port` of a `--egress-policy` value: the host is everything before the last colon.
fn host_port_from_runner_arg(pattern: &str) -> Option<HostPattern> {
    let (host, port) = pattern.rsplit_once(':')?;
    if host.is_empty() {
        return None;
    }
    Some(HostPattern::new(host, port.parse().ok()?))
}

impl fmt::Display for HostPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

/// What a jail may reach through its egress shim and host relay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EgressPolicy {
    /// Nothing: no shim is started and no proxy environment is set.
    None,
    /// Any `host:port`. The default because it is what every jail had before policies existed,
    /// and every recipe-built agent jail keeps it until its own `#agent-tools` node declares hosts.
    #[default]
    Any,
    /// Exactly these hosts.
    Hosts(Vec<HostPattern>),
}

/// A `--egress-policy` value the runner cannot read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EgressPolicyArgError {
    pub arg: String,
    pub reason: String,
}

impl fmt::Display for EgressPolicyArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "egress policy `{}`: {}", self.arg, self.reason)
    }
}

impl std::error::Error for EgressPolicyArgError {}

impl EgressPolicy {
    /// Whether this policy lets the jail reach `host:port`.
    pub fn admits(&self, host: &str, port: u16) -> bool {
        match self {
            EgressPolicy::None => false,
            EgressPolicy::Any => true,
            EgressPolicy::Hosts(patterns) => patterns.iter().any(|p| p.matches(host, port)),
        }
    }

    /// The policy as the runner's `--egress-policy` value: `none`, `any`, or
    /// `hosts:<host:port>,<host:port>…`.
    pub fn to_runner_arg(&self) -> String {
        match self {
            EgressPolicy::None => "none".to_string(),
            EgressPolicy::Any => "any".to_string(),
            EgressPolicy::Hosts(patterns) => {
                let hosts: Vec<String> = patterns.iter().map(ToString::to_string).collect();
                format!("hosts:{}", hosts.join(","))
            }
        }
    }

    /// Read back what [`Self::to_runner_arg`] wrote. Anything else is refused, never read as `any`.
    pub fn from_runner_arg(arg: &str) -> Result<Self, EgressPolicyArgError> {
        let refuse = |reason: String| EgressPolicyArgError {
            arg: arg.to_string(),
            reason,
        };
        match arg {
            "none" => Ok(EgressPolicy::None),
            "any" => Ok(EgressPolicy::Any),
            other => {
                let Some(list) = other.strip_prefix("hosts:") else {
                    return Err(refuse(
                        "expected `none`, `any` or `hosts:<host:port>,…`".to_string(),
                    ));
                };
                if list.is_empty() {
                    return Ok(EgressPolicy::Hosts(Vec::new()));
                }
                list.split(',')
                    .map(|pattern| {
                        host_port_from_runner_arg(pattern)
                            .ok_or_else(|| refuse(format!("`{pattern}` is not `host:port`")))
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(EgressPolicy::Hosts)
            }
        }
    }
}
