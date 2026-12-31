use serde::{Deserialize, Serialize};
use tddy_actions_tools::ArgvItem;

use super::CodingAgentSpec;

impl CodingAgentSpec {
    /// The parameter names the spec's `run.argv` template binds — `{name}` placeholders, `if:`
    /// conditions and `splice:` lists, recursively. The argv template is the agent's CLI arg
    /// schema, so this is read from it rather than restated: a caller asks whether the launch
    /// takes a `permission_mode`, a `model`, a `chat_id`, without naming the agent.
    pub fn argv_params(&self) -> std::collections::BTreeSet<String> {
        fn placeholders(text: &str, into: &mut std::collections::BTreeSet<String>) {
            let mut rest = text;
            while let Some(open) = rest.find('{') {
                let Some(close) = rest[open..].find('}') else {
                    return;
                };
                let name = &rest[open + 1..open + close];
                if !name.is_empty() {
                    into.insert(name.to_string());
                }
                rest = &rest[open + close + 1..];
            }
        }
        fn walk(items: &[ArgvItem], into: &mut std::collections::BTreeSet<String>) {
            for item in items {
                match item {
                    ArgvItem::Lit(text) => placeholders(text, into),
                    ArgvItem::When { if_, then, else_ } => {
                        into.insert(if_.clone());
                        walk(then, into);
                        walk(else_, into);
                    }
                    ArgvItem::Splice { splice } => {
                        into.insert(splice.clone());
                    }
                }
            }
        }
        let mut params = std::collections::BTreeSet::new();
        walk(&self.run.argv, &mut params);
        params
    }

    /// Whether the spec's `run.argv` binds `param` (see [`Self::argv_params`]).
    pub fn binds_argv_param(&self, param: &str) -> bool {
        self.argv_params().contains(param)
    }

    /// The curated catalogue: `(id, label)` pairs and the default model id.
    pub fn curated_models(&self) -> (Vec<(String, String)>, String) {
        (
            self.agent
                .models
                .curated
                .iter()
                .map(|model| (model.id().to_string(), model.label().to_string()))
                .collect(),
            self.agent.models.default.clone(),
        )
    }
}

/// One curated model: its id, and the label a picker shows for it. Written in YAML either as the
/// bare id (`opus`, whose label is the id) or as `{ id: opus, label: "Claude Opus (latest)" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CuratedModel {
    /// The bare id; its label is the id.
    Id(String),
    /// The id with its picker's label.
    Labelled { id: String, label: String },
}

impl CuratedModel {
    /// The model id passed to the agent.
    pub fn id(&self) -> &str {
        match self {
            CuratedModel::Id(id) => id,
            CuratedModel::Labelled { id, .. } => id,
        }
    }

    /// The label a picker shows; the id for a bare entry.
    pub fn label(&self) -> &str {
        match self {
            CuratedModel::Id(id) => id,
            CuratedModel::Labelled { label, .. } => label,
        }
    }
}

/// The models an agent offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelsSection {
    pub default: String,
    pub curated: Vec<CuratedModel>,
    /// The command that lists the agent's models (`["{binary}", "models"]`), rendered with the run
    /// grammar; `None` for an agent whose catalogue is `curated` (`#agent-tools 8/12`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_command: Option<Vec<ArgvItem>>,
    /// The launch adapter (`tddy_agent_backend::adapters::LaunchAdapters`) that reads
    /// `list_command`'s stdout — `opencode-models`. Set exactly when `list_command` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
}
