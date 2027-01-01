use tddy_changeset_format::changeset::model::Changeset;
use std::collections::BTreeMap;

/// Resolve model for a goal: CLI override > changeset `models` > optional recipe defaults.
pub fn resolve_model(
    changeset: Option<&Changeset>,
    goal: &str,
    cli_model: Option<&str>,
    recipe_defaults: Option<&BTreeMap<String, String>>,
) -> Option<String> {
    if let Some(m) = cli_model {
        return Some(m.to_string());
    }
    if let Some(c) = changeset {
        if let Some(m) = c.models.get(goal) {
            return Some(m.clone());
        }
    }
    recipe_defaults.and_then(|d| d.get(goal).cloned())
}
