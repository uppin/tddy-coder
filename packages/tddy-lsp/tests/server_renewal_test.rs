//! A server whose root changed is replaced by one that is told what the root is now.
//!
//! Driven against the deterministic `fake_lsp`, whose settings are made from a file in its root.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tddy_lsp::{
    LanguageId, LaunchSpec, LspAllowList, LspError, LspKey, LspRegistry, ProcessOutcome,
    ProcessStart, ProcessToken, RootSettings, RootSettingsSource, SpawnObserver,
};
use tddy_task_contract::MemTasks;

/// The file in a root that its server's settings are made from.
const WHAT_IS_BUILT: &str = "built";

/// Settings that carry what [`WHAT_IS_BUILT`] holds.
struct WhatIsBuilt;

impl RootSettingsSource for WhatIsBuilt {
    fn command(&self, root: &Path) -> Result<Option<std::process::Command>, String> {
        let mut command = std::process::Command::new("cat");
        command.arg(WHAT_IS_BUILT).current_dir(root);
        Ok(Some(command))
    }

    fn settings(&self, mut options: Value, output: &str) -> Result<Value, String> {
        options["built"] = json!(output);
        Ok(options)
    }

    fn describe(&self) -> String {
        "what is built".to_string()
    }
}

/// What became of the language servers, in order. A command that makes settings is left out.
#[derive(Clone, Default)]
struct ServersSeen(Arc<Mutex<Vec<&'static str>>>);

impl ServersSeen {
    fn in_order(&self) -> Vec<&'static str> {
        self.0.lock().expect("seen").clone()
    }
}

/// The token of a process [`ServersSeen`] leaves out.
const NOT_A_SERVER: ProcessToken = ProcessToken(0);

impl SpawnObserver for ServersSeen {
    fn started(&self, process: &ProcessStart) -> ProcessToken {
        if process.program == "cat" {
            return NOT_A_SERVER;
        }
        self.0.lock().expect("seen").push("started");
        ProcessToken(1)
    }

    fn ended(&self, token: ProcessToken, _outcome: &ProcessOutcome) {
        if token.0 != NOT_A_SERVER.0 {
            self.0.lock().expect("seen").push("ended");
        }
    }
}

/// A root of a test's own, removed with it.
struct ARoot(PathBuf);

impl ARoot {
    /// A root whose server is told that `built` is built in it. `test` names the test.
    fn where_is_built(built: &str, test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tddy-lsp-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a root");
        now_building(&path, built);
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ARoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn now_building(root: &Path, built: &str) {
    std::fs::write(root.join(WHAT_IS_BUILT), built).expect("the file is written");
}

fn a_registry_seen_by(seen: &ServersSeen) -> LspRegistry {
    let launch = LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )))
    .with_initialization_options(json!({}))
    .with_root_settings(RootSettings::new(WhatIsBuilt));
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, launch);
    LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60))
        .with_spawn_observer(Arc::new(seen.clone()))
}

fn the_key_of(root: &Path) -> LspKey {
    LspKey {
        root: root.to_path_buf(),
        language: LanguageId::RUST,
    }
}

#[tokio::test]
async fn a_server_is_replaced_after_it_has_ended_by_one_told_what_its_root_is_now() {
    // Given a running server, and a root that has changed since it started
    let root = ARoot::where_is_built("one", "replaced");
    let seen = ServersSeen::default();
    let registry = a_registry_seen_by(&seen);
    let first = registry
        .get_or_spawn(the_key_of(root.path()))
        .await
        .expect("the server starts");
    let bound = Duration::from_secs(77);
    first.client.set_request_timeout(bound);
    now_building(root.path(), "two");

    // When it is renewed
    let fresh = first
        .client
        .renew()
        .await
        .expect("the server is renewed")
        .expect("its root changed");

    // Then the old one had ended before the new one started, and the new one knows the root as it is
    assert_eq!(seen.in_order(), ["started", "ended", "started"]);
    let told = fresh
        .request_raw("tddy/initializeParams", Value::Null)
        .await
        .expect("the new server answers");
    assert_eq!(told["initializationOptions"], json!({"built": "two"}));
    assert_eq!(fresh.request_timeout(), bound);

    // And it is the one the registry holds, while the old client says it was replaced
    let held = registry
        .get(&the_key_of(root.path()))
        .await
        .expect("a server is held");
    assert!(Arc::ptr_eq(&held.client, &fresh));
    assert!(first.client.was_replaced() && !fresh.was_replaced());
}

#[tokio::test]
async fn a_server_whose_root_is_what_it_was_told_stays() {
    // Given a running server and a root that has not changed
    let root = ARoot::where_is_built("one", "stays");
    let seen = ServersSeen::default();
    let registry = a_registry_seen_by(&seen);
    let first = registry
        .get_or_spawn(the_key_of(root.path()))
        .await
        .expect("the server starts");

    // When
    let renewed = first.client.renew().await.expect("the settings are made");

    // Then
    assert!(renewed.is_none());
    assert_eq!(seen.in_order(), ["started"]);
    assert!(!first.client.was_replaced());
}

#[tokio::test]
async fn a_server_whose_root_cannot_be_described_again_keeps_running() {
    // Given a running server whose root no longer has what its settings are made from
    let root = ARoot::where_is_built("one", "undescribed");
    let seen = ServersSeen::default();
    let registry = a_registry_seen_by(&seen);
    let first = registry
        .get_or_spawn(the_key_of(root.path()))
        .await
        .expect("the server starts");
    std::fs::remove_file(root.path().join(WHAT_IS_BUILT)).expect("the file is removed");

    // When
    let refused = first.client.renew().await;

    // Then
    assert!(matches!(refused, Err(LspError::ServerNotStarted { .. })));
    assert_eq!(seen.in_order(), ["started"]);
    assert!(!first.client.was_replaced());
}
