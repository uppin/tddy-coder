//! What `DescribeSessionStartOptions` is asked, and what it answers.

use serde::{Deserialize, Serialize};

/// What the calling agent narrows the answer by. Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartOptionsQuery {
    /// The host to describe; empty is this host.
    pub daemon_instance_id: String,
    /// The session type the start is for: its harness runs the provider accounts offered, and, when
    /// no `agent` is named, its own harness is the agent whose models are listed.
    pub session_type: String,
    /// The agent whose models to list.
    pub agent: String,
    /// List this provider account's models instead of the agent's vendor's.
    pub provider_account_id: String,
}

/// One choice with an id and the label the form shows for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelledChoice {
    pub id: String,
    pub label: String,
}

/// One provider account as the accounts that can run a harness are offered: whether it can, and why
/// not (the accounts service's own verdict).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderRouteChoice {
    pub account_id: String,
    pub label: String,
    pub preset: String,
    pub supported: bool,
    pub reason: String,
}

/// One host a daemon reaches through a remote shell, as `StartSession` can be addressed at it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedHostChoice {
    /// What `StartSession`'s `target` names: `<parent>/ssh/<alias>` or
    /// `<parent>/coder/<account>/<owner>/<workspace>`.
    pub id: String,
    pub label: String,
    /// `ssh` or `coder`.
    pub kind: String,
    /// The daemon the session actually starts on; the agent runs on the derived host.
    pub parent_daemon_instance_id: String,
    /// Whether a session can start on it now.
    pub usable: bool,
    /// Why not, in the daemon's words, when `usable` is false.
    pub unusable_reason: String,
}

/// The models one agent (or provider account) runs, and the one the form preselects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChoices {
    pub default: String,
    pub choices: Vec<LabelledChoice>,
}

/// The effort levels one coding agent takes (its spec's `coding_agent.effort`), under the session
/// type that starts it (`#orchestrators` 3/11).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEffortLevels {
    pub session_type: String,
    /// The level the spec preselects; empty leaves the agent's own default.
    pub default: String,
    pub levels: Vec<String>,
}

/// `DescribeSessionStartOptions`'s answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartOptions {
    /// The host that answered: this daemon's id.
    pub daemon_instance_id: String,
    /// The session types this host declares (its tool files' `extensions.session`), each with its
    /// label. `workspace` — a worktree with no agent — is always startable besides, and declared by
    /// nothing.
    pub session_types: Vec<LabelledChoice>,
    pub agents: Vec<LabelledChoice>,
    pub models: ModelChoices,
    /// Why `models` is empty, when the query could not name a list of models. Empty when it could.
    pub models_unavailable: String,
    /// The effort levels of every coding agent on this host that declares any, in the registry's
    /// order; an agent missing from it takes no effort.
    pub effort_levels: Vec<AgentEffortLevels>,
    pub provider_routes: Vec<ProviderRouteChoice>,
    /// Why `provider_routes` is empty, when no accounts could be asked: none is attached on this
    /// host, the harness is unnamed or has no provider accounts, or the caller's vault refused.
    pub provider_routes_unavailable: String,
    pub ssh_config_hosts: Vec<String>,
    /// Why `ssh_config_hosts` is empty, when the host could not list its SSH config.
    pub ssh_config_hosts_unavailable: String,
    /// The hosts this host reaches through a remote shell — its SSH config aliases and the
    /// caller's Coder workspaces — each startable by naming its `id` as `StartSession`'s `target`
    /// (`#remote-shell` 11/11). A wildcard `Host` entry (`coder config-ssh`'s `Host coder.*`) is
    /// not an alias and is not here; the workspaces it would reach are.
    pub derived_hosts: Vec<DerivedHostChoice>,
    /// Why `derived_hosts` is empty, when the host could not list them. Empty when it could.
    pub derived_hosts_unavailable: String,
    /// Qualified `name@daemon_instance_id`, as `specialized_agents` takes them.
    pub subagents: Vec<String>,
    pub branches: Vec<String>,
}
