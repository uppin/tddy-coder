//! Accounting a coding agent's conversation: whether the session would account it, and registering
//! it where the session's usage stream finds it.
//!
//! The evaluation itself is behind the [`UsageAccounting`] port the daemon installs.

use std::path::Path;
use std::sync::Arc;

use tddy_coding_agent_specs_api::api::CodingAgents;
use tddy_coding_subagent_api::api::{CodingAgentLaunch, UsageReading};
use tddy_rpc::Status;
use tddy_usage_api::api::{UsageAccounting, UsageContext, UsageSection};
use tddy_usage_records::{read_usage_context_on, register_conversation_on, RegisteredConversation};

/// What accounting a conversation needs, read before its agent starts.
pub(crate) struct AccountedBinding {
    spec_id: String,
    section: UsageSection,
    /// The session's main conversation, which this one is nested under.
    parent_id: String,
    usage: Arc<dyn UsageAccounting>,
}

/// The binding the session would account a conversation of `spec_id` with. `None` when the agent's
/// spec declares no usage binding or the session has no recorded main conversation to nest under;
/// refused when there are both and no accounting is installed.
pub(crate) fn accounted_binding(
    fs: &dyn tddy_fs_contract::Fs,
    coding_agents: &dyn CodingAgents,
    session_dir: &Path,
    spec_id: &str,
    usage: Option<&Arc<dyn UsageAccounting>>,
) -> Result<Option<AccountedBinding>, Status> {
    let Some(section) = coding_agents
        .get(spec_id)
        .and_then(|spec| spec.agent.usage.clone())
    else {
        return Ok(None);
    };
    let Some(parent_id) =
        read_usage_context_on(fs, session_dir).and_then(|context| context.conversation_id)
    else {
        return Ok(None);
    };
    let usage = usage.cloned().ok_or_else(|| {
        Status::failed_precondition(format!(
            "coding agent '{spec_id}' cannot start: its usage is accounted and this daemon has no usage accounting configured"
        ))
    })?;
    Ok(Some(AccountedBinding {
        spec_id: spec_id.to_string(),
        section,
        parent_id,
        usage,
    }))
}

/// Register the conversation where the session's usage stream finds it, nested under the session's
/// main conversation, and return how its own totals are read. `None` when it could not be
/// registered.
///
/// `agent_home` is the agent's HOME — its OS user's home, the rule the session's own usage context
/// uses.
/// TODO(usage-binding): a conversation's `context_tokens` stays 0. Occupancy is the last record's
/// *input* (input + cache counters of one turn), and a binding only aggregates whole counters — an
/// `aggregate: last` would not answer it either (`#usage-binding 4/5`); it needs a per-record input
/// read the binding has no field for.
pub(crate) fn register_usage_conversation(
    fs: &Arc<dyn tddy_fs_contract::Fs>,
    binding: AccountedBinding,
    session_dir: &Path,
    launch: &CodingAgentLaunch,
    agent_home: Option<std::path::PathBuf>,
    agent_name: &str,
    conversation_id: &str,
) -> Option<UsageReading> {
    let registered = RegisteredConversation {
        spec_id: binding.spec_id,
        conversation_id: conversation_id.to_string(),
        agent_home: agent_home.clone(),
        worktree: Some(launch.worktree.clone()),
        parent_id: binding.parent_id,
        agent_label: agent_name.to_string(),
    };
    if let Err(e) = register_conversation_on(&**fs, session_dir, &registered) {
        log::warn!("usage: could not register conversation {conversation_id}: {e}");
        return None;
    }
    Some(UsageReading {
        usage: binding.usage,
        section: binding.section,
        ctx: UsageContext {
            agent_home,
            session_dir: session_dir.to_path_buf(),
            conversation_id: Some(conversation_id.to_string()),
            worktree: Some(launch.worktree.clone()),
            agent_label: agent_name.to_string(),
            fallback_model: launch.def.model.clone(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_coding_agent_specs_api::api::session_type::DeclaredSessionType;
    use tddy_coding_agent_specs_api::api::CodingAgentSpec;
    use tddy_coding_subagent_api::api::CodingAgentDef;
    use tddy_rpc::Code;
    use tddy_usage_api::api::ConversationRecord;
    use tddy_usage_records::{
        registered_conversations_on, write_usage_context_on, UsageContextFile,
    };

    const MAIN_CONVERSATION: &str = "main-conv";
    const SUBAGENT_CONVERSATION: &str = "sub-conv";

    fn a_launch(harness: &str, session_dir: &Path) -> CodingAgentLaunch {
        CodingAgentLaunch {
            def: CodingAgentDef {
                name: "fix-the-parser".to_string(),
                label: None,
                harness: harness.to_string(),
                model: "a-model".to_string(),
                provider_account: None,
            },
            session_id: "s-1".to_string(),
            session_os_user: "nobody".to_string(),
            worktree: session_dir.join("worktree"),
            managed: false,
            session_token: "t".to_string(),
            conversation_id: Some(SUBAGENT_CONVERSATION.to_string()),
            session_dir: Some(session_dir.to_path_buf()),
        }
    }

    fn a_session_with_a_main_conversation(session_dir: &Path, spec_id: &str) {
        write_usage_context_on(
            &tddy_fs_testing::DiskFs,
            session_dir,
            &UsageContextFile {
                spec_id: spec_id.to_string(),
                agent_home: None,
                conversation_id: Some(MAIN_CONVERSATION.to_string()),
                worktree: None,
                model: None,
            },
        )
        .expect("a usage context");
    }

    /// A host that declares the one agent `claude`, whose spec declares a usage binding.
    struct OnlyClaude(CodingAgentSpec);

    impl CodingAgents for OnlyClaude {
        fn all(&self) -> Vec<&CodingAgentSpec> {
            vec![&self.0]
        }

        fn get(&self, id: &str) -> Option<&CodingAgentSpec> {
            (id == self.0.id).then_some(&self.0)
        }

        fn for_session_type(&self, _session_type: &str) -> Option<&CodingAgentSpec> {
            None
        }

        fn session_type_of(&self, _id: &str) -> Option<&str> {
            None
        }

        fn session_types(&self) -> Vec<&DeclaredSessionType> {
            Vec::new()
        }
    }

    fn a_host_declaring_an_accounted_agent() -> OnlyClaude {
        let file: serde_yaml::Value =
            serde_yaml::from_str(tddy_coding_agent_specs_files::CLAUDE_SPEC_YAML)
                .expect("the spec is YAML");
        let spec = CodingAgentSpec {
            id: "claude".to_string(),
            run: serde_yaml::from_value(file["run"].clone()).expect("its run section"),
            agent: serde_yaml::from_value(file["extensions"]["coding_agent"].clone())
                .expect("its coding_agent section"),
        };
        assert!(
            spec.agent.usage.is_some(),
            "claude declares a usage binding"
        );
        OnlyClaude(spec)
    }

    /// Accounting that finds nothing: what is registered and attached is what is under test.
    #[derive(Debug)]
    struct NothingAccounted;

    impl UsageAccounting for NothingAccounted {
        fn account(&self, _section: &UsageSection, _ctx: &UsageContext) -> Vec<ConversationRecord> {
            Vec::new()
        }

        fn session_usage(
            &self,
            _session_dir: &Path,
            _binding_for: &dyn Fn(&str) -> Option<UsageSection>,
        ) -> Vec<ConversationRecord> {
            Vec::new()
        }
    }

    fn accounted(
        registry: &dyn CodingAgents,
        session_dir: &Path,
        spec_id: &str,
        usage: Option<&Arc<dyn UsageAccounting>>,
    ) -> Result<Option<AccountedBinding>, Status> {
        accounted_binding(
            &tddy_fs_testing::DiskFs,
            registry,
            session_dir,
            spec_id,
            usage,
        )
    }

    fn nothing_accounted() -> Arc<dyn UsageAccounting> {
        Arc::new(NothingAccounted)
    }

    #[test]
    fn a_registered_subagent_is_nested_under_the_sessions_main_conversation_with_its_reading() {
        // Given — a session whose main conversation is recorded
        let registry = a_host_declaring_an_accounted_agent();
        let spec_id = registry.0.id.clone();
        let session_dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        a_session_with_a_main_conversation(session_dir.path(), &spec_id);

        // When
        let binding = accounted(
            &registry,
            session_dir.path(),
            &spec_id,
            Some(&nothing_accounted()),
        )
        .expect("accounting is installed")
        .expect("the session accounts this agent");
        let reading = register_usage_conversation(
            &tddy_fs_testing::disk_fs(),
            binding,
            session_dir.path(),
            &a_launch(&spec_id, session_dir.path()),
            Some(home.path().to_path_buf()),
            "fix-the-parser",
            SUBAGENT_CONVERSATION,
        )
        .expect("a reading is attached");

        // Then
        assert_eq!(
            reading.ctx.conversation_id.as_deref(),
            Some(SUBAGENT_CONVERSATION)
        );
        let registered = registered_conversations_on(&tddy_fs_testing::DiskFs, session_dir.path());
        assert_eq!(
            registered
                .iter()
                .map(|c| (
                    c.conversation_id.as_str(),
                    c.parent_id.as_str(),
                    c.agent_label.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![(SUBAGENT_CONVERSATION, MAIN_CONVERSATION, "fix-the-parser")]
        );
    }

    #[test]
    fn a_session_with_no_recorded_main_conversation_registers_nothing() {
        // Given
        let registry = a_host_declaring_an_accounted_agent();
        let spec_id = registry.0.id.clone();
        let session_dir = tempfile::tempdir().unwrap();

        // When
        let binding = accounted(
            &registry,
            session_dir.path(),
            &spec_id,
            Some(&nothing_accounted()),
        )
        .expect("accounting is installed");

        // Then
        assert!(binding.is_none());
    }

    #[test]
    fn an_open_the_session_would_account_is_refused_without_usage_accounting() {
        // Given — a session whose main conversation is recorded, on a daemon with no accounting
        let registry = a_host_declaring_an_accounted_agent();
        let spec_id = registry.0.id.clone();
        let session_dir = tempfile::tempdir().unwrap();
        a_session_with_a_main_conversation(session_dir.path(), &spec_id);

        // When
        let refusal = accounted(&registry, session_dir.path(), &spec_id, None)
            .err()
            .expect("the open is refused");

        // Then
        assert_eq!(refusal.code, Code::FailedPrecondition);
        assert!(
            refusal.message.contains("no usage accounting configured"),
            "{}",
            refusal.message
        );
    }
}
