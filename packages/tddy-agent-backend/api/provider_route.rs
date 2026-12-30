//! The values a provider route is made of: what a harness process is given to run on an account.
//! What decides them stays in the implementation (`tddy_agent_backend::provider_route`).

/// A secret route value. Its `Debug` never shows the value, so a route can be logged.
#[derive(Clone, PartialEq, Eq)]
pub struct RouteSecret(String);

impl RouteSecret {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The value, for the one place that hands it to a child process.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for RouteSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RouteSecret(<redacted>)")
    }
}

/// A file a route needs beside the session, written owner-only in the session directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteFile {
    /// File name within the session directory.
    pub name: String,
    pub contents: String,
}

/// What a harness process is given to run on an account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HarnessRoute {
    /// Non-secret environment.
    pub env: Vec<(String, String)>,
    /// Environment that carries a credential: never logged, never on argv, delivered to the agent
    /// child only.
    pub secret_env: Vec<(String, RouteSecret)>,
    /// Files the harness reads, written in the session directory.
    pub files: Vec<RouteFile>,
    /// Extra command-line arguments.
    pub args: Vec<String>,
}

// --- The route support values a spec declares (`coding_agent.route`) ---

use serde::{Deserialize, Serialize};

/// A kind of model-provider endpoint a route can point an agent at. Written in YAML as its
/// snake_case word, and on the wire (`AgentInfo.route_providers`) the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// An endpoint serving Anthropic Messages.
    Anthropic,
    /// An endpoint serving OpenAI Responses.
    OpenaiResponses,
    /// An endpoint serving OpenAI Chat Completions.
    OpenaiChat,
    /// Meta's own endpoint (the `meta` preset), whatever protocol it serves.
    Meta,
}

impl ProviderKind {
    /// The word a spec, and the agent catalog, write it as.
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::OpenaiResponses => "openai_responses",
            ProviderKind::OpenaiChat => "openai_chat",
            ProviderKind::Meta => "meta",
        }
    }
}

impl std::fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How a provider route reaches the agent process, named after the body format it is — never
/// after an agent. `Default` is a parse default only: a spec without a `route` section is not
/// routable, whatever this says.
///
/// A spec still writing a removed word (`args`, `config_file`) is refused at load naming its
/// replacement (`route.shape `args` was renamed to `toml_args``).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteShape {
    /// Environment variables only (Anthropic Messages' base URL and key, or a key alone).
    #[default]
    Env,
    /// `-c key=value` TOML overrides on the command line (was `args`).
    TomlArgs,
    /// A JSON configuration file named in the environment (was `config_file`).
    JsonConfigFile,
    /// The JSON configuration carried inline in the variable the spec's `route.config_env` names
    /// (OpenCode's `OPENCODE_CONFIG_CONTENT`): no file is written, and the route's plain
    /// environment holds it, so every launch path renders it as it renders any route variable.
    InlineConfig,
}

impl RouteShape {
    /// The YAML word the spec writes for this shape (`route.shape`), as refusals name it.
    pub fn word(self) -> &'static str {
        match self {
            RouteShape::Env => "env",
            RouteShape::TomlArgs => "toml_args",
            RouteShape::JsonConfigFile => "json_config_file",
            RouteShape::InlineConfig => "inline_config",
        }
    }
}

impl<'de> Deserialize<'de> for RouteShape {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let word = String::deserialize(deserializer)?;
        match word.as_str() {
            "env" => Ok(RouteShape::Env),
            "toml_args" => Ok(RouteShape::TomlArgs),
            "json_config_file" => Ok(RouteShape::JsonConfigFile),
            "inline_config" => Ok(RouteShape::InlineConfig),
            "args" => Err(serde::de::Error::custom(
                "route.shape `args` was renamed to `toml_args`",
            )),
            "config_file" => Err(serde::de::Error::custom(
                "route.shape `config_file` was renamed to `json_config_file`",
            )),
            other => Err(serde::de::Error::custom(format!(
                "unknown route.shape `{other}`; expected `env`, `toml_args`, `json_config_file` or `inline_config`"
            ))),
        }
    }
}

/// What a route can do with one agent: the providers it can point the agent at, and the shape it
/// takes. No providers means the agent cannot be routed — it always runs on its own vendor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouteSupport {
    pub providers: Vec<ProviderKind>,
    pub shape: RouteShape,
}

impl RouteSupport {
    /// Whether any provider route can point the agent elsewhere.
    pub fn is_routable(&self) -> bool {
        !self.providers.is_empty()
    }
}

/// What a route body knows about one agent, built from its spec
/// (`tddy_coding_agent_specs::routed_agent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedAgent {
    /// The agent id, named in every refusal.
    pub id: String,
    /// The operator-facing name refusals lead with: `coding_agent.product`, or the id.
    pub product: String,
    /// `coding_agent.route.{providers, shape}`; no providers for a spec without `route`.
    pub support: RouteSupport,
    /// `coding_agent.route.key_env`: the variable every body but the Anthropic-env one hands the
    /// key in. A body that needs it refuses an agent without one (`NotYetRoutable`).
    pub key_env: Option<String>,
    /// `coding_agent.route.config_env`: the variable an `inline_config` body carries the route's
    /// configuration in (and a `json_config_file` launch names its file in). An `inline_config`
    /// body refuses an agent without one (`NotYetRoutable`).
    pub config_env: Option<String>,
}

/// The providers a route body exists for in `shape` — what the drift test pins every built-in
/// spec's `route.providers` against.
pub fn bodies_accept(shape: RouteShape) -> &'static [ProviderKind] {
    match shape {
        RouteShape::Env => &[ProviderKind::Anthropic, ProviderKind::Meta],
        RouteShape::TomlArgs => &[ProviderKind::OpenaiResponses],
        RouteShape::JsonConfigFile | RouteShape::InlineConfig => {
            &[ProviderKind::OpenaiResponses, ProviderKind::OpenaiChat]
        }
    }
}

/// The route file's name inside a session directory.
pub const PROVIDER_ROUTE_FILENAME: &str = "provider-route.json";
