//! Conversation-id adapters: what mints the id a session's conversation is known by before its
//! agent's first start (`#agent-tools 14/19`). Named by a spec's
//! `coding_agent.conversation: { kind: minted, adapter: … }` and held in [`super::LaunchAdapters`].
//!
//! `cursor-create-chat` runs `<binary> create-chat` in the session's worktree: Cursor prints a
//! **bare** chat id on stdout and exits 0. The mint is bounded: it runs at most
//! [`ConversationMint::deadline`] and is then killed, so a CLI that never answers cannot hang a
//! start.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

/// [`CursorCreateChat`]'s name.
pub const CURSOR_CREATE_CHAT: &str = "cursor-create-chat";

/// `create-chat` prints a **bare** chat id on stdout and exits 0 ("Create a new empty chat and
/// return its ID" — cursor-agent 2026.07.23). Anything else — no output, a banner, a prompt, an
/// error message — is not a chat id, and pinning it to the session would send every later resume
/// into a chat that does not exist.
pub fn parse_created_chat_id(stdout: &str) -> Result<String, String> {
    let chat_id = stdout.trim();
    if chat_id.is_empty() {
        return Err("printed no chat id on stdout".to_string());
    }
    if chat_id.chars().any(char::is_control) {
        return Err(format!(
            "printed {chat_id:?} on stdout, which holds terminal control characters, not a chat id"
        ));
    }
    if chat_id.split_whitespace().count() > 1 {
        return Err(format!(
            "printed {chat_id:?} on stdout, which is not a bare chat id"
        ));
    }
    Ok(chat_id.to_string())
}

pub use tddy_agent_backend_api::api::adapters::{
    AgentOnTarget, ConversationIdAdapter, ConversationMint, ConversationMintError, TargetAgentRun,
};

/// `<binary> create-chat`, its stdout a bare chat id (cursor-agent 2026.07.23).
#[derive(Debug, Clone, Copy, Default)]
pub struct CursorCreateChat;

#[async_trait]
impl ConversationIdAdapter for CursorCreateChat {
    fn name(&self) -> &str {
        CURSOR_CREATE_CHAT
    }

    async fn mint_on_target(
        &self,
        agent: &dyn AgentOnTarget,
        deadline: Duration,
    ) -> Result<String, ConversationMintError> {
        let command = "the target's `create-chat`";
        let run = agent
            .run(&["create-chat"], deadline)
            .await
            .map_err(|reason| {
                ConversationMintError::Failed(format!("{command} could not be run: {reason}"))
            })?;
        if run.status != Some(0) {
            let status = run
                .status
                .map_or("a signal".to_string(), |code| format!("status {code}"));
            return Err(ConversationMintError::Failed(format!(
                "{command} exited with {status}: {}",
                run.stderr.trim()
            )));
        }
        // A target shell may run the agent under a terminal (`coder ssh` always does), so its
        // stdout carries terminal escapes — queries before the id, a show-cursor on a line after
        // it — and a login shell may print its own banner first: the id is the last line left
        // once the escapes are gone, and Cursor accepts only a UUID.
        let printed = without_terminal_escapes(&run.stdout);
        let last_line = printed
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("");
        let chat_id = parse_created_chat_id(last_line)
            .map_err(|e| ConversationMintError::Failed(format!("{command} {e}")))?;
        if !is_uuid(&chat_id) {
            return Err(ConversationMintError::Failed(format!(
                "{command} printed {chat_id:?} as its last line, which is not a chat id (a UUID); \
                 its whole stdout was {:?}",
                run.stdout
            )));
        }
        Ok(chat_id)
    }

    async fn mint(&self, mint: ConversationMint<'_>) -> Result<String, ConversationMintError> {
        let command = format!("`{} create-chat`", mint.binary.display());
        let mut child = tokio::process::Command::new(mint.binary);
        child
            .arg("create-chat")
            .current_dir(mint.workdir)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        crate::agent_env::apply_agent_child_env(child.as_std_mut(), mint.env);
        // `output()` owns the child; dropping its future at the deadline kills it (`kill_on_drop`).
        let output = match tokio::time::timeout(mint.deadline, child.output()).await {
            Err(_) => {
                return Err(ConversationMintError::TimedOut {
                    after: mint.deadline,
                })
            }
            Ok(Err(e)) => {
                return Err(ConversationMintError::Failed(format!(
                    "{command} could not be run in {}: {e}",
                    mint.workdir.display()
                )))
            }
            Ok(Ok(output)) => output,
        };
        if !output.status.success() {
            return Err(ConversationMintError::Failed(format!(
                "{command} exited with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        parse_created_chat_id(&String::from_utf8_lossy(&output.stdout))
            .map_err(|e| ConversationMintError::Failed(format!("{command} {e}")))
    }
}

/// `text` with its terminal escape sequences and carriage returns removed: CSI (`ESC [ … final`),
/// OSC (`ESC ] … BEL` or `ESC ] … ESC \\`), and two-byte `ESC x` sequences.
fn without_terminal_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{07}' {
                            break;
                        }
                        if c == '\u{1b}' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Whether `id` is a hyphenated UUID (`8-4-4-4-12` hex digits), the only chat id Cursor accepts.
fn is_uuid(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(group, len)| group.len() == len && group.chars().all(|c| c.is_ascii_hexdigit()))
}
