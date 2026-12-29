//! Launch adapters: the Rust code an interactive (PTY) coding agent's launch reads its *own*
//! output through, by name (`#agent-tools 8/12`).
//!
//! Feature docs: `docs/ft/daemon/{opencode,muse,warp}-cli-session.md`.
//!
//! A [`super::StreamAdapter`] reads a headless turn's stdout as it streams. These read something
//! else, after the fact: the stdout of a model-listing command (`opencode models`), and a PTY
//! session's terminal output once the agent exits (Warp's `warp --resume <TOKEN>` banner). Their
//! shapes share nothing with a stream, so they are their own small traits and their own registry
//! rather than more methods on [`super::AdapterRegistry`]. A spec only **names** one
//! (`coding_agent.models.adapter`, `coding_agent.resume.adapter`), and a name [`LaunchAdapters`]
//! does not hold is refused when the spec loads.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use super::{
    AntigravityModels, ConversationIdAdapter, CursorCreateChat, CursorModels, OpenCodeModels,
    WarpResumeToken,
};
use crate::backend::BackendModels;

pub use tddy_agent_backend_api::api::adapters::{ModelsAdapter, ResumeTokenAdapter};

/// The launch adapters this build has, by name.
#[derive(Clone, Default)]
pub struct LaunchAdapters {
    models: BTreeMap<String, Arc<dyn ModelsAdapter>>,
    resume_tokens: BTreeMap<String, Arc<dyn ResumeTokenAdapter>>,
    conversation_ids: BTreeMap<String, Arc<dyn ConversationIdAdapter>>,
}

impl fmt::Debug for LaunchAdapters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchAdapters")
            .field("models", &self.models.keys().collect::<Vec<_>>())
            .field(
                "resume_tokens",
                &self.resume_tokens.keys().collect::<Vec<_>>(),
            )
            .field(
                "conversation_ids",
                &self.conversation_ids.keys().collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl LaunchAdapters {
    /// Every launch adapter this build registers: [`super::OPENCODE_MODELS`]
    /// ([`super::OpenCodeModels`]), [`super::WARP_RESUME_TOKEN`] ([`super::WarpResumeToken`]) and
    /// [`super::CURSOR_CREATE_CHAT`] ([`super::CursorCreateChat`]).
    pub fn builtin() -> Self {
        let models: [Arc<dyn ModelsAdapter>; 3] = [
            Arc::new(AntigravityModels),
            Arc::new(OpenCodeModels),
            Arc::new(CursorModels),
        ];
        let resume_token: Arc<dyn ResumeTokenAdapter> = Arc::new(WarpResumeToken);
        let conversation_id: Arc<dyn ConversationIdAdapter> = Arc::new(CursorCreateChat);
        Self {
            models: models
                .into_iter()
                .map(|adapter| (adapter.name().to_string(), adapter))
                .collect(),
            resume_tokens: BTreeMap::from([(resume_token.name().to_string(), resume_token)]),
            conversation_ids: BTreeMap::from([(
                conversation_id.name().to_string(),
                conversation_id,
            )]),
        }
    }

    /// The models adapter registered as `name`.
    pub fn models(&self, name: &str) -> Option<Arc<dyn ModelsAdapter>> {
        self.models.get(name).cloned()
    }

    /// The resume-token adapter registered as `name`.
    pub fn resume_token(&self, name: &str) -> Option<Arc<dyn ResumeTokenAdapter>> {
        self.resume_tokens.get(name).cloned()
    }

    /// The conversation-id adapter registered as `name` (`#agent-tools 14/19`).
    pub fn conversation_id(&self, name: &str) -> Option<Arc<dyn ConversationIdAdapter>> {
        self.conversation_ids.get(name).cloned()
    }

    /// The registered conversation-id adapters' names, in order.
    pub fn conversation_id_names(&self) -> impl Iterator<Item = &str> {
        self.conversation_ids.keys().map(String::as_str)
    }

    /// The registered models adapters' names, in order.
    pub fn models_names(&self) -> impl Iterator<Item = &str> {
        self.models.keys().map(String::as_str)
    }

    /// The registered resume-token adapters' names, in order.
    pub fn resume_token_names(&self) -> impl Iterator<Item = &str> {
        self.resume_tokens.keys().map(String::as_str)
    }
}

impl tddy_agent_backend_api::api::adapters::LaunchAdapterRegistry for LaunchAdapters {
    fn models(&self, name: &str) -> Option<Arc<dyn ModelsAdapter>> {
        LaunchAdapters::models(self, name)
    }
    fn resume_token(&self, name: &str) -> Option<Arc<dyn ResumeTokenAdapter>> {
        LaunchAdapters::resume_token(self, name)
    }
    fn conversation_id(&self, name: &str) -> Option<Arc<dyn super::ConversationIdAdapter>> {
        LaunchAdapters::conversation_id(self, name)
    }
    fn conversation_id_names(&self) -> Vec<String> {
        LaunchAdapters::conversation_id_names(self)
            .map(str::to_string)
            .collect()
    }
    fn models_names(&self) -> Vec<String> {
        LaunchAdapters::models_names(self)
            .map(str::to_string)
            .collect()
    }
    fn resume_token_names(&self) -> Vec<String> {
        LaunchAdapters::resume_token_names(self)
            .map(str::to_string)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::super::{ANTIGRAVITY_MODELS, CURSOR_MODELS, OPENCODE_MODELS, WARP_RESUME_TOKEN};
    use super::*;

    #[test]
    fn the_builtin_launch_adapters_are_opencode_models_and_warp_resume_token() {
        // Given
        let adapters = LaunchAdapters::builtin();

        // When
        let names = (
            adapters.models_names().collect::<Vec<_>>(),
            adapters.resume_token_names().collect::<Vec<_>>(),
        );

        // Then
        assert_eq!(
            names,
            (
                vec![ANTIGRAVITY_MODELS, CURSOR_MODELS, OPENCODE_MODELS],
                vec![WARP_RESUME_TOKEN]
            )
        );
    }

    #[test]
    fn each_builtin_launch_adapter_answers_to_its_name_and_an_unregistered_name_is_absent() {
        // Given
        let adapters = LaunchAdapters::builtin();

        // When
        let found = (
            adapters
                .models(OPENCODE_MODELS)
                .map(|adapter| adapter.name().to_string()),
            adapters
                .resume_token(WARP_RESUME_TOKEN)
                .map(|adapter| adapter.name().to_string()),
            adapters.models("muse-models").is_none(),
            adapters.resume_token(OPENCODE_MODELS).is_none(),
        );

        // Then
        assert_eq!(
            found,
            (
                Some(OPENCODE_MODELS.to_string()),
                Some(WARP_RESUME_TOKEN.to_string()),
                true,
                true,
            )
        );
    }
}
