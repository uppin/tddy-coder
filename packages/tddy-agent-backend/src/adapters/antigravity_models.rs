//! `antigravity-models`: the catalogue `agy models` prints — one `<id>\t<label>` (or space-aligned
//! `<id>  <label>`) per line, the first the default. Named by `antigravity.yaml`'s
//! `coding_agent.models`.

use super::launch::ModelsAdapter;
use crate::backend::{BackendModel, BackendModels};

/// [`AntigravityModels`]'s name.
pub const ANTIGRAVITY_MODELS: &str = "antigravity-models";

/// Reads `agy models`: blank lines skipped, surrounding whitespace trimmed, each `<id>` and optional
/// `<label>` split on the first whitespace run (`id` used as label when none follows), and the
/// first model the default.
#[derive(Debug, Clone, Copy, Default)]
pub struct AntigravityModels;

impl ModelsAdapter for AntigravityModels {
    fn name(&self) -> &str {
        ANTIGRAVITY_MODELS
    }

    fn parse_models(&self, stdout: &str) -> BackendModels {
        let models: Vec<BackendModel> = stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| match line.split_once(char::is_whitespace) {
                Some((id, rest)) => {
                    let label = rest.trim();
                    let label = if label.is_empty() { id } else { label };
                    BackendModel::new(id, label)
                }
                None => BackendModel::new(line, line),
            })
            .collect();
        let default_model = models
            .first()
            .map(|model| model.id.clone())
            .unwrap_or_default();
        BackendModels {
            models,
            default_model,
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::backend::BackendModel;

    const TAB_SEPARATED_LISTING: &str =
        "gemini-4-neon-high\tGemini 4 Neon (High)\nclaude-opus-5-5-high\tClaude Opus 5.5 (High)\n";

    const SPACE_ALIGNED_LISTING: &str =
        "gemini-4-neon-high             Gemini 4 Neon (High)\ngemini-4-neon-xhigh            Gemini 4 Neon (XHigh)\n";

    #[test]
    fn tab_separated_non_tty_output_parses_ids_labels_and_default() {
        // When
        let models = AntigravityModels.parse_models(TAB_SEPARATED_LISTING);

        // Then
        assert_eq!(
            models,
            BackendModels {
                models: vec![
                    BackendModel::new("gemini-4-neon-high", "Gemini 4 Neon (High)"),
                    BackendModel::new("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
                ],
                default_model: "gemini-4-neon-high".to_string(),
            }
        );
    }

    #[test]
    fn space_aligned_tty_output_parses_ids_and_labels() {
        // When
        let models = AntigravityModels.parse_models(SPACE_ALIGNED_LISTING);

        // Then
        assert_eq!(
            models,
            BackendModels {
                models: vec![
                    BackendModel::new("gemini-4-neon-high", "Gemini 4 Neon (High)"),
                    BackendModel::new("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
                ],
                default_model: "gemini-4-neon-high".to_string(),
            }
        );
    }

    #[test]
    fn bare_model_id_without_label_uses_id_as_label() {
        // When
        let models = AntigravityModels.parse_models("gemini-4-neon-high\n");

        // Then
        assert_eq!(
            models,
            BackendModels {
                models: vec![BackendModel::new(
                    "gemini-4-neon-high",
                    "gemini-4-neon-high"
                )],
                default_model: "gemini-4-neon-high".to_string(),
            }
        );
    }

    #[test]
    fn empty_or_whitespace_only_output_yields_empty_catalogue() {
        // When
        let models = AntigravityModels.parse_models("\n  \t \n");

        // Then
        assert_eq!(
            models,
            BackendModels {
                models: Vec::new(),
                default_model: String::new(),
            }
        );
    }
}
