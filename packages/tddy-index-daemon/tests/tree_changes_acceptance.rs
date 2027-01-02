//! A warm root's server is told what changed on disk since its previous request.
//!
//! A server this process keeps warm outlives every request, and between two of them the tree
//! changes behind it: an `apply` writes a module, a developer hand-writes one. rust-analyzer's own
//! file watcher did not see either on this repository's workspace (1,068 crates): a warm
//! `check --deep` anchored in a module the previous `apply` created never answered, and a type in a
//! hand-written file stayed `_` in an extracted signature. So the host tells the server itself, with
//! the protocol's `workspace/didChangeWatchedFiles`, before handing a warm server to a request.
//!
//! Against the deterministic `fake_lsp`, which replays what it was told as `tddy/watchedFileChanges`.

mod no_analysis;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tddy_index_daemon::index::WorkspaceIndex;
use tddy_lsp::client::LspClient;
use tddy_lsp::{
    LanguageId, LaunchSpec, LspAllowList, LspRegistry, RootSettings, RootSettingsSource,
};
use tddy_task_contract::MemTasks;

/// A host whose warm servers are the deterministic fake.
fn an_index_over_fake_language_servers() -> WorkspaceIndex {
    an_index_over(the_fake())
}

fn the_fake() -> LaunchSpec {
    LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )))
}

/// Server settings that carry what the root's build file says.
struct WhatTheBuildFileSays;

impl RootSettingsSource for WhatTheBuildFileSays {
    fn command(&self, root: &Path) -> Result<Option<std::process::Command>, String> {
        let mut command = std::process::Command::new("cat");
        command.arg("BUILD.bazel").current_dir(root);
        Ok(Some(command))
    }

    fn settings(&self, _options: Value, output: &str) -> Result<Value, String> {
        Ok(json!({ "built": output }))
    }

    fn describe(&self) -> String {
        "what the build file says".to_string()
    }
}

fn an_index_over(launch: LaunchSpec) -> WorkspaceIndex {
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, launch);
    WorkspaceIndex::new(
        LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60)),
        tddy_fs_testing::disk_fs(),
        tddy_workspace_bins::git_stub::git_program(),
        std::sync::Arc::new(no_analysis::NoAnalysis),
    )
}

/// A cargo package on disk, at a canonical path, since that is what the server is told in.
fn a_crate_on_disk() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("a temporary workspace");
    let root = directory.path().canonicalize().expect("the root resolves");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"subject\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("a manifest");
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(root.join("src/lib.rs"), "pub mod runtime;\n").expect("lib.rs");
    std::fs::write(root.join("src/runtime.rs"), "pub fn boot() {}\n").expect("runtime.rs");
    (directory, root)
}

/// What the server has been told changed on disk, in arrival order.
async fn changes_the_server_was_told(client: &LspClient) -> Vec<Value> {
    client
        .request_raw("tddy/watchedFileChanges", Value::Null)
        .await
        .expect("the fake server replays the changes it was told")
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn a_change(root: &Path, relative: &str, kind: u64) -> Value {
    json!({ "uri": format!("file://{}", root.join(relative).display()), "type": kind })
}

const CREATED: u64 = 1;
const CHANGED: u64 = 2;
const DELETED: u64 = 3;

#[tokio::test(flavor = "multi_thread")]
async fn tells_a_warm_server_of_a_module_written_since_its_last_request() {
    // Given a warm root, and a module written and declared behind its server
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    index.client_for(&root).await.expect("a warm server");
    std::fs::write(
        root.join("src/clock_face.rs"),
        "pub fn face() -> u32 { 7 }\n",
    )
    .expect("the new module");
    std::fs::write(
        root.join("src/lib.rs"),
        "pub mod clock_face;\npub mod runtime;\n",
    )
    .expect("its declaration");

    // When the next request reaches the server
    let client: Arc<LspClient> = index.client_for(&root).await.expect("the same server");

    // Then the server has been told the module was created and its parent changed
    assert_eq!(
        changes_the_server_was_told(&client).await,
        vec![
            a_change(&root, "src/clock_face.rs", CREATED),
            a_change(&root, "src/lib.rs", CHANGED),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tells_a_warm_server_of_a_module_removed_since_its_last_request() {
    // Given a warm root whose module is then removed behind its server
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    index.client_for(&root).await.expect("a warm server");
    std::fs::remove_file(root.join("src/runtime.rs")).expect("the module is removed");

    // When the next request reaches the server
    let client = index.client_for(&root).await.expect("the same server");

    // Then the server has been told the module is gone
    assert_eq!(
        changes_the_server_was_told(&client).await,
        vec![a_change(&root, "src/runtime.rs", DELETED)]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tells_a_warm_server_nothing_when_its_tree_has_not_changed() {
    // Given a warm root whose tree nobody touches
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    index.client_for(&root).await.expect("a warm server");

    // When two more requests reach the server
    index.client_for(&root).await.expect("the same server");
    let client = index.client_for(&root).await.expect("the same server");

    // Then it has been told of no change
    assert_eq!(
        changes_the_server_was_told(&client).await,
        Vec::<Value>::new()
    );
}

/// Each change is told once: a request after the one that announced it has nothing new to say.
#[tokio::test(flavor = "multi_thread")]
async fn tells_a_warm_server_of_each_change_once() {
    // Given a warm root, a module written behind its server, and one request that announced it
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    index.client_for(&root).await.expect("a warm server");
    std::fs::write(
        root.join("src/clock_face.rs"),
        "pub fn face() -> u32 { 7 }\n",
    )
    .expect("the new module");
    index.client_for(&root).await.expect("the same server");

    // When another request reaches the server
    let client = index.client_for(&root).await.expect("the same server");

    // Then the module's creation was told exactly once
    assert_eq!(
        changes_the_server_was_told(&client).await,
        vec![a_change(&root, "src/clock_face.rs", CREATED)]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn replaces_a_bazel_root_s_server_when_a_build_file_has_changed() {
    // Given a warm Bazel root, and a crate then given a new target behind its server
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    std::fs::write(root.join("MODULE.bazel"), "").expect("the module file");
    std::fs::write(root.join("BUILD.bazel"), "").expect("the build file");
    let first = index.client_for(&root).await.expect("a warm server");
    std::fs::write(
        root.join("BUILD.bazel"),
        "rust_library(name = \"subject\")\n",
    )
    .expect("the new target");

    // When the next request reaches the root
    let second = index.client_for(&root).await.expect("a server");

    // Then it is a new server, which reads the tree for itself
    assert!(!Arc::ptr_eq(&first, &second), "the server was kept");
    assert_eq!(
        changes_the_server_was_told(&second).await,
        Vec::<Value>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn keeps_a_bazel_root_s_server_when_only_sources_have_changed() {
    // Given a warm Bazel root whose source then changes
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_crate_on_disk();
    std::fs::write(root.join("MODULE.bazel"), "").expect("the module file");
    let first = index.client_for(&root).await.expect("a warm server");
    std::fs::write(root.join("src/runtime.rs"), "pub fn boot_all() {}\n").expect("the source");

    // When the next request reaches the root
    let second = index.client_for(&root).await.expect("the same server");

    // Then the server is the one it had, told of the change
    assert!(Arc::ptr_eq(&first, &second), "the server was replaced");
    assert_eq!(
        changes_the_server_was_told(&second).await,
        vec![a_change(&root, "src/runtime.rs", CHANGED)]
    );
}

/// A Bazel root with a build file that is then changed behind its server.
fn a_bazel_crate_on_disk() -> (tempfile::TempDir, PathBuf) {
    let (directory, root) = a_crate_on_disk();
    std::fs::write(root.join("MODULE.bazel"), "").expect("the module file");
    std::fs::write(root.join("BUILD.bazel"), "").expect("the build file");
    (directory, root)
}

fn declaring_a_new_target(root: &Path) {
    std::fs::write(
        root.join("BUILD.bazel"),
        "rust_library(name = \"subject\")\n",
    )
    .expect("the new target");
}

#[tokio::test(flavor = "multi_thread")]
async fn keeps_the_server_an_operation_is_using_and_replaces_it_once_the_operation_is_done() {
    // Given an operation that has a Bazel root's turn and its server, and a build file it writes
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_bazel_crate_on_disk();
    let turn = index.hold(&root).await;
    let in_use = index
        .client_for_turn(&root, &turn)
        .await
        .expect("a warm server");
    declaring_a_new_target(&root);

    // When another request reaches the root meanwhile, and again once the turn is given up
    let meanwhile = index.client_for(&root).await.expect("a server");
    drop(turn);
    let afterwards = index.client_for(&root).await.expect("a server");

    // Then the operation keeps its server, which the later request replaces
    assert!(
        Arc::ptr_eq(&in_use, &meanwhile),
        "the server was taken away"
    );
    assert!(!Arc::ptr_eq(&in_use, &afterwards), "the change was lost");
}

#[tokio::test(flavor = "multi_thread")]
async fn replaces_the_server_for_the_next_operation_that_takes_the_turn() {
    // Given a warm Bazel root whose build file then changes
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_bazel_crate_on_disk();
    let first = index.client_for(&root).await.expect("a warm server");
    declaring_a_new_target(&root);

    // When an operation takes the root's turn and asks for its server
    let turn = index.hold(&root).await;
    let second = index.client_for_turn(&root, &turn).await.expect("a server");

    // Then it is a new one
    assert!(!Arc::ptr_eq(&first, &second), "the server was kept");
}

#[tokio::test(flavor = "multi_thread")]
async fn fails_a_request_in_flight_saying_its_server_was_replaced() {
    // Given a request the server of a Bazel root has not answered
    let index = an_index_over_fake_language_servers();
    let (_workspace, root) = a_bazel_crate_on_disk();
    let first = index.client_for(&root).await.expect("a warm server");
    let in_flight = tokio::spawn({
        let (index, root, client) = (index.clone(), root.clone(), Arc::clone(&first));
        async move {
            let request = client.request_raw("tddy/neverAnswers", Value::Null);
            index.answer_of(&root, &client, request).await
        }
    });

    // When the server is replaced
    declaring_a_new_target(&root);
    index.client_for(&root).await.expect("a new server");

    // Then the request fails at once, saying why
    let refusal = tokio::time::timeout(Duration::from_secs(30), in_flight)
        .await
        .expect("the request does not wait out its bound")
        .expect("the task ran")
        .expect_err("a dropped server answers nothing");
    assert_eq!(refusal.code(), tddy_rpc::Code::Unavailable);
    assert!(
        refusal.message().ends_with("was replaced: ask again"),
        "{}",
        refusal.message()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn fails_a_request_in_flight_saying_an_operation_replaced_its_server() {
    // Given a request the server of a Bazel root has not answered, its settings made for the root
    let index =
        an_index_over(the_fake().with_root_settings(RootSettings::new(WhatTheBuildFileSays)));
    let (_workspace, root) = a_bazel_crate_on_disk();
    let first = index.client_for(&root).await.expect("a warm server");
    let in_flight = tokio::spawn({
        let (index, root, client) = (index.clone(), root.clone(), Arc::clone(&first));
        async move {
            let request = client.request_raw("tddy/neverAnswers", Value::Null);
            index.answer_of(&root, &client, request).await
        }
    });

    // When an operation changes what is built and goes on with a fresh server
    declaring_a_new_target(&root);
    let fresh = first.renew().await.expect("the server is renewed");
    assert!(fresh.is_some(), "the server was kept");

    // Then the request fails at once, saying why
    let refusal = tokio::time::timeout(Duration::from_secs(30), in_flight)
        .await
        .expect("the request does not wait out its bound")
        .expect("the task ran")
        .expect_err("a server that has ended answers nothing");
    assert_eq!(refusal.code(), tddy_rpc::Code::Unavailable);
    assert!(
        refusal.message().ends_with("was replaced: ask again"),
        "{}",
        refusal.message()
    );
}
