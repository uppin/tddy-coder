//! The evaluation behind [`UsageAccounting`]: a session's binding, its subagent accounting file and
//! the conversations registered for it, over the files on disk.

use std::path::Path;
use std::sync::Arc;

use tddy_usage_records::{
    read_usage_context_on, registered_conversations_on, RegisteredConversation,
};

use crate::gather::{account_on, gather_session_usage_on};
use crate::{ConversationRecord, UsageAccounting, UsageContext, UsageSection};

/// Usage accounting over the files a session's agents write, read through `fs`.
#[derive(Debug)]
pub struct FileUsage {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl FileUsage {
    /// Accounting that reads through `fs`.
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl UsageAccounting for FileUsage {
    fn account(&self, section: &UsageSection, ctx: &UsageContext) -> Vec<ConversationRecord> {
        account_on(&*self.fs, section, ctx)
    }

    fn session_usage(
        &self,
        session_dir: &Path,
        binding_for: &dyn Fn(&str) -> Option<UsageSection>,
    ) -> Vec<ConversationRecord> {
        gather_session_usage_for_on(&*self.fs, session_dir, binding_for)
    }
}

/// The session's usage snapshot from its recorded context: the binding `binding_for` returns for
/// its spec, evaluated by [`crate::gather_session_usage_on`]. A session with no context reports only
/// its tddy subagent conversations.
///
/// `fs` is the filesystem port it goes through.
pub fn gather_session_usage_for_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    binding_for: &dyn Fn(&str) -> Option<UsageSection>,
) -> Vec<ConversationRecord> {
    let mut records = match read_usage_context_on(fs, session_dir) {
        None => {
            let ctx = UsageContext {
                agent_home: None,
                session_dir: session_dir.to_path_buf(),
                conversation_id: None,
                worktree: None,
                agent_label: String::new(),
                fallback_model: String::new(),
            };
            gather_session_usage_on(fs, None, &ctx)
        }
        Some(file) => {
            let section = binding_for(&file.spec_id);
            let ctx = UsageContext {
                agent_home: file.agent_home,
                session_dir: session_dir.to_path_buf(),
                conversation_id: file.conversation_id,
                worktree: file.worktree,
                agent_label: file.spec_id,
                fallback_model: file.model.unwrap_or_default(),
            };
            gather_session_usage_on(fs, section.as_ref(), &ctx)
        }
    };
    let known: Vec<String> = records.iter().map(|r| r.id.clone()).collect();
    for conversation in registered_conversations_on(fs, session_dir) {
        if known.contains(&conversation.conversation_id) {
            continue;
        }
        records.extend(registered_rows(fs, session_dir, &conversation, binding_for));
    }
    records
}

/// The rows of one registered conversation under its own agent's binding, its top row nested under
/// the conversation it was registered with. No binding for its spec, no rows.
fn registered_rows(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    conversation: &RegisteredConversation,
    binding_for: &dyn Fn(&str) -> Option<UsageSection>,
) -> Vec<ConversationRecord> {
    let Some(section) = binding_for(&conversation.spec_id) else {
        return Vec::new();
    };
    let ctx = UsageContext {
        agent_home: conversation.agent_home.clone(),
        session_dir: session_dir.to_path_buf(),
        conversation_id: Some(conversation.conversation_id.clone()),
        worktree: conversation.worktree.clone(),
        agent_label: conversation.agent_label.clone(),
        fallback_model: String::new(),
    };
    let mut rows = account_on(fs, &section, &ctx);
    for row in &mut rows {
        if row.id == conversation.conversation_id {
            row.parent_id = Some(conversation.parent_id.clone());
        }
    }
    rows
}
