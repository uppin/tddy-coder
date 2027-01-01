//! A coding conversation's totals are what its agent's binding finds in the files the conversation
//! writes, evaluated by the real accounting of `tddy-usage` (`#usage-binding 3/5`).

use std::path::Path;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_agent_backend::adapters::AdapterError;
use tddy_coding_subagent::CodingAgentSession;
use tddy_coding_subagent_api::api::sessions::UsageReading;
use tddy_discovery::openai::TokenUsage;
use tddy_discovery::subagent::SubagentSession as _;
use tddy_usage::{FileUsage, UsageContext, UsageSection};

const A_TAPPED_BINDING: &str = r#"
sources:
  - format: jsonl
    main:
      path: "{session_dir}/usage/{conversation_id}.jsonl"
    record:
      where: [{ field: type, equals: result }]
      aggregate: sum
      tokens: { input: usage.input_tokens, output: usage.output_tokens }
"#;

/// A conversation that is never prompted: the session under test only reads its usage.
struct AnUnusedConversation;

#[async_trait::async_trait]
impl tddy_agent_backend::ConversationDriver for AnUnusedConversation {
    async fn prompt_turn(
        &self,
        _prompt: String,
        _updates: Option<tddy_agent_backend::AcpUpdateSink>,
    ) -> Result<tddy_agent_backend::AcpTurnEnd, AdapterError> {
        Err(AdapterError::InvocationFailed(
            "an unused conversation takes no turn".to_string(),
        ))
    }

    async fn cancel_turn(&self) -> Result<(), AdapterError> {
        Ok(())
    }
}

fn a_session_reading(session_dir: &Path, conversation_id: &str) -> CodingAgentSession {
    let section: UsageSection = serde_yaml::from_str(A_TAPPED_BINDING).expect("a binding");
    let reading = UsageReading {
        usage: Arc::new(FileUsage::new(tddy_fs_testing::disk_fs())),
        section,
        ctx: UsageContext {
            agent_home: None,
            session_dir: session_dir.to_path_buf(),
            conversation_id: Some(conversation_id.to_string()),
            worktree: None,
            agent_label: "an-agent".to_string(),
            fallback_model: String::new(),
        },
    };
    CodingAgentSession::over(Arc::new(AnUnusedConversation), "a-model".to_string())
        .with_usage_reading(reading)
}

#[tokio::test]
async fn cumulative_usage_reads_the_tapped_totals() {
    // Given — two tapped turns of the conversation
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("usage")).unwrap();
    std::fs::write(
        dir.path().join("usage").join("conv-1.jsonl"),
        concat!(
            r#"{"type":"result","usage":{"input_tokens":100,"output_tokens":10}}"#,
            "\n",
            r#"{"type":"result","usage":{"input_tokens":50,"output_tokens":5}}"#,
            "\n"
        ),
    )
    .unwrap();
    let session = a_session_reading(dir.path(), "conv-1");

    // When
    let usage = session.cumulative_usage();

    // Then
    assert_eq!(
        usage,
        TokenUsage {
            input_tokens: 150,
            output_tokens: 15
        }
    );
}

#[tokio::test]
async fn a_conversation_that_has_tapped_nothing_yet_reports_zero() {
    let dir = tempfile::tempdir().unwrap();
    let session = a_session_reading(dir.path(), "conv-1");

    assert_eq!(session.cumulative_usage(), TokenUsage::default());
}
