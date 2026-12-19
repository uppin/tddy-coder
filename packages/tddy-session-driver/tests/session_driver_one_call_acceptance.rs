//! Acceptance: `tddy-session-driver` starts a session the way a daemon start does on a host whose
//! launch script is installed — one call through `~/.tddy/bin/tddy-start-session`, the agent in a
//! tmux session the driver then attaches to (`--launch-script`) — and settles the session's git key
//! first when told the project's remote (`--git-url`): a locked key is a `KEY_UNLOCK` step that
//! `session_status` shows and `answer_key_prompt` answers, loaded into the workspace's own agent.
//!
//! The workspace is this machine, through the stand-in `coder`; its launch script and `tmux` are
//! stand-ins, its key, `ssh-keygen`, `ssh-agent` and `ssh-add` are real.
//!
//! Docs: packages/tddy-session-driver/docs/architecture.md.

mod support;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};

use support::{ADriver, AMachine};

/// An agent that announces itself, then answers every line it reads.
const AN_AGENT_THAT_ANSWERS: &str = "#!/bin/sh\n\
     printf 'ACME READY\\n'\n\
     while IFS= read -r line; do printf 'acme heard: %s\\n' \"$line\"; done\n";

const SESSION_ID: &str = "7f0c1d2e-3b4a-4c5d-8e9f-0a1b2c3d4e5f";
const PROJECT_REMOTE: &str = "git@github.com:acme/alpha.git";
const THE_PASSPHRASE: &str = "correct horse";

/// The text a `tools/call` response carries, parsed as JSON.
fn answer_of(response: &Value) -> Value {
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text in {response}"));
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

#[tokio::test]
async fn a_launch_script_start_makes_one_call_and_drives_the_agent_in_its_tmux_session() {
    // Given a workspace with the host launch script installed
    let machine = AMachine::with_a_launch_script(AN_AGENT_THAT_ANSWERS);
    let mut driver = ADriver::started(machine.driver_as_the_workspace_login(&[
        "--launch-script",
        "--session-id",
        SESSION_ID,
    ]))
    .await;

    // When the session is started, typed into and stopped
    let started = driver.answer("start_session", json!({})).await;
    let ready = driver
        .answer(
            "wait_for_text",
            json!({ "text": "ACME READY", "timeout_secs": 20 }),
        )
        .await;
    driver
        .answer("send_keys", json!({ "text": "hello", "keys": ["Enter"] }))
        .await;
    let heard = driver
        .answer(
            "wait_for_text",
            json!({ "text": "acme heard: hello", "timeout_secs": 20 }),
        )
        .await;
    let stopped = driver.answer("stop_session", json!({})).await;
    let status = driver.answer("session_status", json!({})).await;

    // Then one call to the script started the agent, as the manifest names it, in the worktree,
    // the driver's terminal was that agent's, and the stop ended its tmux session
    assert_eq!(started["state"], json!("running"), "{started}");
    assert_eq!(machine.launch_script_calls(), 1);
    let manifest = machine
        .launch_manifest()
        .expect("the script was handed a manifest");
    assert_eq!(manifest["session_id"], json!(SESSION_ID));
    assert_eq!(
        manifest["worktree_path"],
        json!(machine.worktree().display().to_string())
    );
    assert_eq!(manifest["agent_argv"], json!(["acme"]));
    // The script builds the agent's PATH on the target: a manifest value is exported verbatim, so
    // one naming `~` or `$PATH` would replace the login's (#1267)
    assert_eq!(manifest["environment"].get("PATH"), None, "{manifest}");
    assert_eq!(ready["matched"], json!(true), "{ready}");
    assert_eq!(heard["matched"], json!(true), "{heard}");
    assert_eq!(stopped["state"], json!("exited"));
    assert_eq!(status["state"], json!("exited"), "{status}");
    assert_eq!(
        machine.killed_tmux_sessions(),
        vec![format!("tddy-{SESSION_ID}")]
    );
}

#[tokio::test]
async fn a_launch_script_start_on_a_workspace_without_the_script_fails_naming_it() {
    // Given a workspace whose launch script was never installed
    let machine = AMachine::with_a_launch_script(AN_AGENT_THAT_ANSWERS);
    std::fs::remove_file(machine.home().join(".tddy/bin/tddy-start-session"))
        .expect("the script is removed");
    let mut driver =
        ADriver::started(machine.driver_as_the_workspace_login(&["--launch-script"])).await;

    // When the session is started
    let (failure, is_error) = driver.call("start_session", json!({})).await;

    // Then the start fails naming the script, and nothing was launched
    assert!(is_error, "the start failed: {failure}");
    assert!(failure.contains("tddy-start-session"), "{failure}");
    assert_eq!(machine.launch_script_calls(), 0);
}

#[tokio::test]
async fn a_locked_git_key_is_a_key_unlock_step_answered_over_mcp_and_loaded_on_the_workspace() {
    // Given a workspace whose GitHub key is locked, and no agent holding it
    let machine = AMachine::with_a_launch_script(AN_AGENT_THAT_ANSWERS)
        .whose_git_key_is_locked_with(THE_PASSPHRASE);
    let mut driver = ADriver::started(machine.driver_as_the_workspace_login(&[
        "--launch-script",
        "--git-url",
        PROJECT_REMOTE,
    ]))
    .await;

    // When the session is started, and the key prompt it raises is answered
    let start = driver
        .send_request(
            "tools/call",
            json!({ "name": "start_session", "arguments": {} }),
        )
        .await;
    let prompted = driver
        .answer("wait_for_key_prompt", json!({ "timeout_secs": 30 }))
        .await;
    let asking = driver.answer("session_status", json!({})).await;
    let answered = driver
        .answer("answer_key_prompt", json!({ "passphrase": THE_PASSPHRASE }))
        .await;
    let started = answer_of(&driver.response_to(start, "start_session").await);
    let holds = machine.workspace_agent_holds_the_key();
    driver.answer("stop_session", json!({})).await;
    machine.stop_the_workspace_agent();

    // Then the start waited on the key, named it, loaded the answer and went on to run the agent —
    // and no answer echoes the passphrase back
    assert_eq!(prompted["asking"], json!(true), "{prompted}");
    assert_eq!(asking["state"], json!("starting"), "{asking}");
    assert_eq!(asking["step"], json!("KEY_UNLOCK"), "{asking}");
    assert_eq!(asking["key"], prompted["key"], "{asking}");
    let key = asking["key"].as_str().unwrap_or_default();
    assert!(key.contains(".ssh/id_ed25519"), "{asking}");
    assert!(!answered.to_string().contains(THE_PASSPHRASE), "{answered}");
    assert_eq!(started["state"], json!("running"), "{started}");
    assert!(holds, "the workspace's agent holds the key");
}

#[tokio::test]
async fn a_git_key_prompt_nobody_answers_fails_the_start_naming_the_key() {
    // Given a workspace whose GitHub key is locked, and a prompt that waits one second
    let machine = AMachine::with_a_launch_script(AN_AGENT_THAT_ANSWERS)
        .whose_git_key_is_locked_with(THE_PASSPHRASE);
    let mut driver = ADriver::started(machine.driver_as_the_workspace_login(&[
        "--launch-script",
        "--git-url",
        PROJECT_REMOTE,
        "--key-prompt-wait-secs",
        "1",
    ]))
    .await;

    // When the session is started and nobody answers
    let (failure, is_error) = driver.call("start_session", json!({})).await;
    machine.stop_the_workspace_agent();

    // Then the start failed naming the key, and no agent was launched
    assert!(is_error, "the start failed: {failure}");
    assert!(failure.contains("id_ed25519"), "{failure}");
    assert_eq!(machine.launch_script_calls(), 0);
}
