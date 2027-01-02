//! Nothing a server writes is lost on its way to the client, however much it writes at once and
//! however slowly the client takes it in.
//!
//! A lost piece is worse than a lost message: what follows it no longer starts at a message, so no
//! later answer is recognised, and every request waits for a server that answered long ago.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspKey, LspRegistry, LspService};
use tddy_task_contract::MemTasks;

/// How many entries the settings of a large workspace have. A Bazel workspace's describe every
/// crate it builds, hundreds of thousands of values.
const ENTRIES_OF_LARGE_SETTINGS: usize = 50_000;

/// Far longer than the client needs for the whole burst; what it bounds is a wait that never ends.
const AN_ANSWER_THAT_WAS_LOST: Duration = Duration::from_secs(40);

/// A server whose launch has the settings of a large workspace.
async fn a_server_of_a_large_workspace() -> Arc<LspService> {
    let crates: Vec<Value> = (0..ENTRIES_OF_LARGE_SETTINGS)
        .map(|number| json!({ "crate": number }))
        .collect();
    let mut allow = LspAllowList::new();
    allow.allow(
        LanguageId::RUST,
        LaunchSpec::new(env!("CARGO_BIN_EXE_fake_lsp"))
            .with_workspace_configuration(json!({ "rust-analyzer": { "crates": crates } })),
    );
    LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60))
        .get_or_spawn(LspKey {
            root: PathBuf::from("/workspace"),
            language: LanguageId::RUST,
        })
        .await
        .expect("the fake server starts")
}

/// The answer to `method`, or a panic saying it never came.
async fn the_answer_to(service: &LspService, method: &str) -> Value {
    service.client.set_request_timeout(AN_ANSWER_THAT_WAS_LOST);
    service
        .client
        .request_raw(method, Value::Null)
        .await
        .unwrap_or_else(|error| panic!("the client never saw the answer to `{method}`: {error}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_behind_a_burst_of_output_reaches_its_caller() {
    // Given a server of a large workspace
    let service = a_server_of_a_large_workspace().await;

    // When it reports thousands of things before it answers
    let reported = the_answer_to(&service, "tddy/floodStdout").await;

    // Then the answer arrives
    assert_eq!(reported, json!(3000));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_after_a_burst_of_output_are_still_answered() {
    // Given a server of a large workspace that has just reported thousands of things
    let service = a_server_of_a_large_workspace().await;
    the_answer_to(&service, "tddy/floodStdout").await;

    // When it is asked something else
    let initialized_with = the_answer_to(&service, "tddy/initializeParams").await;

    // Then that is answered too
    assert_eq!(initialized_with["rootUri"], json!("file:///workspace"));
}
