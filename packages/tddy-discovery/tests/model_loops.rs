//! Integration tests: the model loops a program installs open a conversation with what they were
//! given.

use tddy_discovery::agent_def::SubagentTool;
use tddy_discovery::api::subagent::{ModelLoop, ModelLoops};
use tddy_discovery::subagent::{CodebaseAccess, SpecializedModelLoops};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A provider that answers every turn at once.
async fn a_model_that_answers() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "choices": [{
                "message": { "role": "assistant", "content": "src/lib.rs" },
                "finish_reason": "stop"
            }]
        })))
        .mount(&server)
        .await;
    server
}

fn a_model_loop_on(base_url: String) -> ModelLoop {
    ModelLoop {
        base_url,
        model: "some-model".to_string(),
        api_key: None,
        max_turns: 2,
        access: CodebaseAccess::local(tddy_fs_testing::disk_fs()),
        system_prompt: Some("Name files only.".to_string()),
        tools: vec![SubagentTool::Read],
        worktree_sync: None,
    }
}

#[tokio::test]
async fn a_conversation_is_opened_with_the_model_prompt_and_tools_it_was_given() {
    // Given
    let server = a_model_that_answers().await;
    let mut session = SpecializedModelLoops.open(a_model_loop_on(server.uri()));

    // When
    session
        .prompt("Where is the entry point?")
        .await
        .expect("the turn runs against the stub provider");

    // Then
    let requests = server.received_requests().await.expect("recorded requests");
    let sent: serde_json::Value =
        serde_json::from_slice(&requests[0].body).expect("a JSON request body");
    assert_eq!(sent["model"], "some-model");
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(sent["messages"][0]["content"], "Name files only.");
    assert_eq!(sent["tools"].as_array().map(Vec::len), Some(1));
    assert_eq!(sent["tools"][0]["function"]["name"], "Read");
}
