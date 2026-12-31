//! A language server is the price of a root's first use, paid for the code's own language and given
//! back once the root goes unused (feature doc: docs/ft/coder/warm-code-intelligence-daemon.md).
//!
//! - `Warm` starts the servers for the languages the root holds: rust-analyzer for a Rust workspace
//!   (a `Cargo.toml` at its root), an extension language's server for a tree of that language — and
//!   never rust-analyzer for a tree that is not Rust.
//! - A restructure run whose plan touches only an extension language's file starts no
//!   rust-analyzer.
//! - A root nobody has used for the registry's idle limit is let go: its watchers read `IDLE`, and
//!   its next use starts the server again. A root in use is never let go.
//!
//! Hosts are built as production builds them. The language tests run the built-ins plus the
//! installed `demo-toml` extension, the built-in Rust support and the extension's `fake-ls` both
//! launching `tddy-lsp`'s deterministic `fake_lsp`, so no real language server runs. Which language
//! a root's servers were started for is read from the host's own `LspRegistry` — the one the entry
//! was built over — through its public `get`. The idle tests inject a short idle limit into that
//! registry; every wait on a stream or on the registry is bounded, so a missing event fails rather
//! than hangs.

#[path = "../../../tests/no_analysis/mod.rs"]
mod no_analysis;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use prost::Message;
use serde_json::json;
use tddy_code_restructuring::backends::rust::RustSupport;
use tddy_code_restructuring::{Fingerprint, SupportRegistry};
use tddy_index_daemon::{
    build_code_index_entry, build_code_index_entry_with_supports, CodeIndexPorts,
};
use tddy_index_daemon_interface::proto::code_index::{
    restructure_event, ApplyRequest, DefinitionRequest, DefinitionResponse, IndexProgress,
    IndexState, RestructureEvent, SourcePosition, WarmRequest, WatchRootRequest,
};
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspKey, LspRegistry};
use tddy_task_contract::MemTasks;
use tddy_zed_extensions::{ExtensionsDir, InstalledExtensions};
use tokio::sync::mpsc;

/// The longest any one awaited event may take. It bounds a failure rather than paces a success:
/// a cold spawn of `fake_lsp` and its `initialize` handshake answer in milliseconds.
const A_STEP: Duration = Duration::from_secs(5);

/// The idle limit the idle tests run their registry with: short enough that a test waits well under
/// a second for a root to be let go, long enough that a request every [`A_USE_EVERY`] keeps it.
const A_SHORT_IDLE_LIMIT: Duration = Duration::from_millis(300);

/// How often [`a_root_in_use_is_not_let_go`] uses its root.
const A_USE_EVERY: Duration = Duration::from_millis(100);

/// The registry idle limit the language tests run with: long enough that nothing is let go mid-test.
const AN_IDLE_LIMIT_NOTHING_REACHES: Duration = Duration::from_secs(600);

const APP: &str = "config/app.toml";
const APP_TOML: &str = "[server]\nhost = \"localhost\"\nport = 8080\n\n[database]\nurl = \"postgres://localhost/app\"\npool = 4\n";

// ---------------------------------------------------------------------------------------------
// Languages

fn rust() -> LanguageId {
    LanguageId::RUST
}

/// The language the installed `demo-toml` extension registers ("Demo TOML").
fn demo_toml() -> LanguageId {
    LanguageId::new("demo-toml")
}

// ---------------------------------------------------------------------------------------------
// Trees

/// A git worktree with no Cargo package, holding `config/app.toml`, committed as its baseline.
fn an_extension_only_worktree() -> tempfile::TempDir {
    let workspace = a_git_worktree();
    std::fs::create_dir_all(workspace.path().join("config")).expect("config dir");
    std::fs::write(workspace.path().join(APP), APP_TOML).expect("write the app config");
    committed(workspace)
}

/// A git worktree holding a package called `subject` whose `src/lib.rs` calls `foo`, plus a TOML
/// config file an installed extension claims — the shape of every real Rust worktree.
fn a_rust_workspace_holding_a_toml_file() -> tempfile::TempDir {
    let workspace = a_rust_workspace_calling_foo();
    std::fs::create_dir_all(workspace.path().join("config")).expect("config dir");
    std::fs::write(workspace.path().join(APP), APP_TOML).expect("write the app config");
    workspace
}

/// A git worktree holding a package called `subject` whose `src/lib.rs` calls `foo`.
fn a_rust_workspace_calling_foo() -> tempfile::TempDir {
    let workspace = a_git_worktree();
    std::fs::create_dir_all(workspace.path().join("src")).expect("src");
    std::fs::write(
        workspace.path().join("src/lib.rs"),
        "pub fn caller() -> u32 {\n    foo()\n}\n\nfn foo() -> u32 {\n    42\n}\n",
    )
    .expect("a source file");
    std::fs::write(
        workspace.path().join("Cargo.toml"),
        "[package]\nname = \"subject\"\nversion = \"0.1.0\"\n",
    )
    .expect("a package manifest");
    workspace
}

fn a_git_worktree() -> tempfile::TempDir {
    let workspace = tempfile::tempdir().expect("a temporary workspace");
    let status = tddy_workspace_bins::git_stub::command()
        .args(["init", "--quiet"])
        .current_dir(workspace.path())
        .status()
        .expect("git init");
    assert!(status.success(), "git init failed");
    workspace
}

/// Commit everything in `workspace` as its baseline, as a tree an apply runs over is.
fn committed(workspace: tempfile::TempDir) -> tempfile::TempDir {
    for args in [
        vec!["add", "--all"],
        vec![
            "-c",
            "user.name=tddy tests",
            "-c",
            "user.email=tests@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--message",
            "baseline",
        ],
    ] {
        let status = tddy_workspace_bins::git_stub::command()
            .args(&args)
            .current_dir(workspace.path())
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?} failed");
    }
    workspace
}

/// `workspace`'s root as the index keys it: canonical, so `/var` and `/private/var` are one root.
fn root_of(workspace: &tempfile::TempDir) -> PathBuf {
    workspace
        .path()
        .canonicalize()
        .expect("the workspace has a canonical path")
}

/// A plan in `root` renaming `port` under `[server]` — line 3 of [`APP_TOML`] — to `new_name`,
/// anchored by item as `restructure anchors` writes it.
fn a_plan_renaming_the_port_key_to(root: &Path, new_name: &str) -> PathBuf {
    let port_line = APP_TOML
        .split('\n')
        .nth(2)
        .expect("line 3 of the app config");
    let op = json!({
        "id": "r1",
        "op": "rename_symbol",
        "anchor": {
            "kind": "item",
            "file": APP,
            "item": format!("{APP}::server::port"),
            "fingerprint": Fingerprint::of(port_line),
        },
        "name": new_name,
    });
    let plan = root.join("rename.jsonl");
    std::fs::write(&plan, format!("{{\"v\":1,\"snapshot\":{{}}}}\n{op}\n"))
        .expect("write the plan");
    plan
}

// ---------------------------------------------------------------------------------------------
// Hosts

/// A host and the registry its language servers live in.
struct AHost {
    entry: tddy_rpc::ServiceEntry,
    servers: LspRegistry,
}

fn the_extension_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tddy-zed-extensions/tests/fixtures")
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create the target");
    for entry in std::fs::read_dir(from).expect("read a fixture dir") {
        let entry = entry.expect("a fixture entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy a fixture file");
        }
    }
}

/// A tddy data dir with `demo-toml` installed, `fake-ls` declared as its language's server, and
/// `settings.json` running `fake_lsp` with `arguments` as `fake-ls`.
fn a_data_dir_serving_demo_toml_with(arguments: &[&str]) -> tempfile::TempDir {
    let data = tempfile::tempdir().expect("a temporary data dir");
    let installed = data.path().join("extensions/installed/demo-toml");
    copy_tree(&the_extension_fixtures().join("demo-toml"), &installed);
    std::fs::create_dir_all(installed.join("grammars")).expect("grammars dir");
    std::fs::copy(
        the_extension_fixtures().join("grammars/tree-sitter-toml/toml.wasm"),
        installed.join("grammars/toml.wasm"),
    )
    .expect("copy the vendored grammar");
    let manifest = installed.join("extension.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[language_servers.fake-ls]\nlanguages = [\"Demo TOML\"]\n");
    std::fs::write(&manifest, text).expect("declare the server");
    let settings = json!({
        "lsp": { "fake-ls": { "binary": {
            "path": tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_fake_lsp")),
            "arguments": arguments,
        } } }
    });
    std::fs::write(
        data.path().join("extensions/settings.json"),
        settings.to_string(),
    )
    .expect("write the settings");
    data
}

/// A host as production builds one: the built-in Rust support, then the extensions installed under
/// `data`, every server `fake_lsp`, the allow-list taken from that registry.
fn a_host_with_the_extensions_under(data: &Path) -> AHost {
    let mut supports = SupportRegistry::with_builtin_rust(RustSupport::launching(
        tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_fake_lsp")),
        tddy_fs_testing::disk_fs(),
    ));
    let failures = supports
        .with_installed_extensions(
            tddy_fs_testing::disk_fs(),
            &ExtensionsDir::under_data_dir(data),
        )
        .expect("the extensions register");
    assert!(
        failures.is_empty(),
        "a grammar failed to load: {failures:?}"
    );
    let servers = LspRegistry::new(
        supports.allow_list(),
        Arc::new(MemTasks::new()),
        AN_IDLE_LIMIT_NOTHING_REACHES,
    );
    let entry = build_code_index_entry_with_supports(
        CodeIndexPorts {
            fs: tddy_fs_testing::disk_fs(),
            git: tddy_workspace_bins::git_stub::git_program(),
            servers: servers.clone(),
            wait_heartbeat: tddy_code_restructuring::backends::rust::WAIT_HEARTBEAT,
            analysis: std::sync::Arc::new(no_analysis::NoAnalysis),
        },
        Arc::new(supports),
    );
    AHost { entry, servers }
}

/// A Rust-only host whose server loads its crate graph at once and answers definitions in its own
/// workspace, its registry letting a server go after `idle_limit` unused.
fn a_rust_host_letting_servers_go_after(idle_limit: Duration) -> AHost {
    let mut spec = LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )))
    .with_capabilities(tddy_code_restructuring::client_capabilities())
    .with_initialization_options(tddy_code_restructuring::server_settings());
    spec.args = vec![
        "--answers-in-its-workspace".to_string(),
        "--loads-crate-graph".to_string(),
    ];
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, spec);
    let servers = LspRegistry::new(allow, Arc::new(MemTasks::new()), idle_limit);
    let entry = build_code_index_entry(CodeIndexPorts {
        fs: tddy_fs_testing::disk_fs(),
        git: tddy_workspace_bins::git_stub::git_program(),
        servers: servers.clone(),
        wait_heartbeat: tddy_code_restructuring::backends::rust::WAIT_HEARTBEAT,
        analysis: std::sync::Arc::new(no_analysis::NoAnalysis),
    });
    AHost { entry, servers }
}

impl AHost {
    /// Whether a server for `language` is held at `root` right now.
    async fn holds_a_server_for(&self, root: &Path, language: LanguageId) -> bool {
        self.servers
            .get(&LspKey {
                root: root.to_path_buf(),
                language,
            })
            .await
            .is_some()
    }

    /// The languages among `[Rust, demo-toml]` a server is held for at `root`, once at least one
    /// is; panics if none is within [`A_STEP`].
    async fn the_languages_served_at(&self, root: &Path) -> Vec<LanguageId> {
        let deadline = tokio::time::Instant::now() + A_STEP;
        loop {
            let mut held = Vec::new();
            for language in [rust(), demo_toml()] {
                if self.holds_a_server_for(root, language.clone()).await {
                    held.push(language);
                }
            }
            if !held.is_empty() {
                return held;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "no language server was started at {} within {A_STEP:?}",
                root.display()
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The server held for Rust at `root`.
    async fn the_rust_server_at(&self, root: &Path) -> Arc<tddy_lsp::LspService> {
        self.servers
            .get(&LspKey {
                root: root.to_path_buf(),
                language: rust(),
            })
            .await
            .expect("a Rust server is held at the root")
    }

    /// Start warming `root`. The stream is returned open; the language tests read the registry, not
    /// the warm's progress.
    async fn warms(&self, root: &Path) -> ProgressStream {
        self.progress_stream(
            "Warm",
            WarmRequest {
                workspace_root: root.to_string_lossy().into_owned(),
            },
        )
        .await
    }

    /// Start watching `root`.
    async fn watches(&self, root: &Path) -> ProgressStream {
        self.progress_stream(
            "WatchRoot",
            WatchRootRequest {
                workspace_root: root.to_string_lossy().into_owned(),
            },
        )
        .await
    }

    /// Ask where the call to `foo` in `root`'s `src/lib.rs` is defined — a use of the root.
    async fn asks_for_the_definition_of_foo_in(&self, root: &Path) -> DefinitionResponse {
        let request = DefinitionRequest {
            workspace_root: root.to_string_lossy().into_owned(),
            file: "src/lib.rs".to_string(),
            position: Some(SourcePosition { line: 2, column: 5 }),
        };
        match self
            .entry
            .service
            .handle_rpc(self.entry.name, "Definition", &a_message_carrying(request))
            .await
        {
            tddy_rpc::RpcResult::Unary(Ok(payload)) => {
                DefinitionResponse::decode(payload.as_slice()).expect("the answer decodes")
            }
            tddy_rpc::RpcResult::Unary(Err(status)) => panic!("Definition was refused: {status:?}"),
            tddy_rpc::RpcResult::ServerStream(_) => panic!("expected a unary answer"),
        }
    }

    /// Apply `plan` at `root` and collect every event the run streams, refusals included.
    async fn applies(
        &self,
        root: &Path,
        plan: &Path,
    ) -> Vec<Result<RestructureEvent, tddy_rpc::Status>> {
        let request = ApplyRequest {
            workspace_root: root.to_string_lossy().into_owned(),
            plan: plan.to_string_lossy().into_owned(),
            dry_run: false,
            resume: false,
            from: None,
            stop_after: None,
        };
        let tddy_rpc::RpcResult::ServerStream(Ok(mut receiver)) = self
            .entry
            .service
            .handle_rpc(self.entry.name, "Apply", &a_message_carrying(request))
            .await
        else {
            panic!("expected a stream of events from Apply");
        };
        let mut events = Vec::new();
        while let Some(next) = receiver.recv().await {
            events.push(next.map(|payload| {
                RestructureEvent::decode(payload.as_slice()).expect("the event decodes")
            }));
        }
        events
    }

    async fn progress_stream<Req: Message>(&self, method: &str, request: Req) -> ProgressStream {
        match self
            .entry
            .service
            .handle_rpc(self.entry.name, method, &a_message_carrying(request))
            .await
        {
            tddy_rpc::RpcResult::ServerStream(Ok(receiver)) => ProgressStream {
                method: method.to_string(),
                receiver,
            },
            tddy_rpc::RpcResult::ServerStream(Err(status)) => {
                panic!("{method} was refused: {status:?}")
            }
            tddy_rpc::RpcResult::Unary(_) => panic!("expected a stream from {method}"),
        }
    }
}

/// An incoming request with no transport metadata — nothing here dispatches on the sender.
fn a_message_carrying<Req: Message>(request: Req) -> tddy_rpc::RpcMessage {
    tddy_rpc::RpcMessage::new(
        request.encode_to_vec(),
        tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    )
}

/// The operations a run applied, refusals panicking with the run's events.
fn the_operations_applied(events: &[Result<RestructureEvent, tddy_rpc::Status>]) -> usize {
    let refusals: Vec<_> = events
        .iter()
        .filter_map(|event| event.as_ref().err())
        .collect();
    assert!(refusals.is_empty(), "the apply was refused: {refusals:?}");
    events
        .iter()
        .filter_map(|event| event.as_ref().ok()?.event.as_ref())
        .filter(|event| matches!(event, restructure_event::Event::Operation(_)))
        .count()
}

// ---------------------------------------------------------------------------------------------
// Progress streams

/// One open `IndexProgress` stream, read message by message with a bound on each.
struct ProgressStream {
    method: String,
    receiver: mpsc::Receiver<Result<Vec<u8>, tddy_rpc::Status>>,
}

impl ProgressStream {
    /// Every message up to and including the first whose state is `state`.
    async fn until(&mut self, state: IndexState) -> Vec<IndexProgress> {
        let mut seen = Vec::new();
        loop {
            let next = tokio::time::timeout(A_STEP, self.receiver.recv())
                .await
                .unwrap_or_else(|_| {
                    panic!(
                        "{} never reported {state:?} within {A_STEP:?} of its last message; it \
                         reported: {seen:#?}",
                        self.method
                    )
                });
            let payload = next
                .unwrap_or_else(|| {
                    panic!(
                        "{} ended without reporting {state:?}: {seen:#?}",
                        self.method
                    )
                })
                .unwrap_or_else(|status| panic!("{} failed: {status:?}", self.method));
            let progress =
                IndexProgress::decode(payload.as_slice()).expect("a progress message decodes");
            let reached = progress.state == state as i32;
            seen.push(progress);
            if reached {
                return seen;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Warming starts the code's own language

#[tokio::test(flavor = "multi_thread")]
async fn warming_a_tree_without_a_cargo_manifest_starts_no_rust_analyzer() {
    // Given a host serving the demo-toml extension, and a worktree holding only a TOML file
    let data = a_data_dir_serving_demo_toml_with(&[]);
    let host = a_host_with_the_extensions_under(data.path());
    let workspace = an_extension_only_worktree();
    let root = root_of(&workspace);

    // When the worktree is warmed, and its first server is up
    let _warm = host.warms(&root).await;
    let served = host.the_languages_served_at(&root).await;

    // Then no rust-analyzer serves it: the tree holds no Rust workspace
    assert!(
        !served.contains(&rust()),
        "rust-analyzer was started for a tree with no Cargo.toml; servers held: {served:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn warming_a_tree_of_an_extension_language_starts_that_language_s_server() {
    // Given a host serving the demo-toml extension, and a worktree holding only a TOML file
    let data = a_data_dir_serving_demo_toml_with(&[]);
    let host = a_host_with_the_extensions_under(data.path());
    let workspace = an_extension_only_worktree();
    let root = root_of(&workspace);

    // When the worktree is warmed
    let _warm = host.warms(&root).await;

    // Then its language's server, and only that, serves it
    assert_eq!(host.the_languages_served_at(&root).await, vec![demo_toml()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn warming_a_rust_workspace_starts_rust_analyzer_and_no_other_language_s_server() {
    // Given a host serving the demo-toml extension, and a Rust workspace that also holds a TOML file
    let data = a_data_dir_serving_demo_toml_with(&[]);
    let host = a_host_with_the_extensions_under(data.path());
    let workspace = a_rust_workspace_holding_a_toml_file();
    let root = root_of(&workspace);

    // When the workspace is warmed
    let _warm = host.warms(&root).await;

    // Then rust-analyzer serves it, and the TOML server waits for a request about a TOML file
    assert_eq!(host.the_languages_served_at(&root).await, vec![rust()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_plan_touches_only_an_extension_file_starts_no_rust_analyzer() {
    // Given a host whose demo-toml server answers renames, and a plan renaming a key of a TOML file
    // in a worktree holding no Rust workspace
    let data = a_data_dir_serving_demo_toml_with(&["--answers-rename"]);
    let host = a_host_with_the_extensions_under(data.path());
    let workspace = an_extension_only_worktree();
    let root = root_of(&workspace);
    let plan = a_plan_renaming_the_port_key_to(&root, "listen_port");

    // When the plan is applied
    let events = host.applies(&root, &plan).await;

    // Then the rename applied without a rust-analyzer ever serving the worktree
    assert_eq!(the_operations_applied(&events), 1, "events: {events:?}");
    assert!(
        !host.holds_a_server_for(&root, rust()).await,
        "the run started rust-analyzer for a tree with no Cargo.toml"
    );
}

// ---------------------------------------------------------------------------------------------
// An unused root is let go

#[tokio::test(flavor = "multi_thread")]
async fn a_root_unused_past_the_idle_limit_is_let_go_and_its_watcher_reads_idle() {
    // Given a Rust workspace whose index a definition request loaded, followed by an open watch
    let host = a_rust_host_letting_servers_go_after(A_SHORT_IDLE_LIMIT);
    let workspace = a_rust_workspace_calling_foo();
    let root = root_of(&workspace);
    let mut watch = host.watches(&root).await;
    watch.until(IndexState::Idle).await;
    host.asks_for_the_definition_of_foo_in(&root).await;
    watch.until(IndexState::Ready).await;

    // When nobody uses the root past the idle limit
    let after_ready = watch.until(IndexState::Idle).await;

    // Then its watcher reads it idle, and no server is held for it any more
    assert_eq!(
        after_ready.last().map(|progress| progress.state),
        Some(IndexState::Idle as i32)
    );
    assert!(
        !host.holds_a_server_for(&root, rust()).await,
        "a root reported idle still holds its server"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_let_go_for_being_unused_is_loaded_again_by_its_next_use() {
    // Given a Rust workspace whose loaded index was let go for being unused
    let host = a_rust_host_letting_servers_go_after(A_SHORT_IDLE_LIMIT);
    let workspace = a_rust_workspace_calling_foo();
    let root = root_of(&workspace);
    let mut watch = host.watches(&root).await;
    watch.until(IndexState::Idle).await;
    host.asks_for_the_definition_of_foo_in(&root).await;
    watch.until(IndexState::Ready).await;
    watch.until(IndexState::Idle).await;

    // When the root is used again
    host.asks_for_the_definition_of_foo_in(&root).await;

    // Then a server loads it again, and the watch follows that load to ready
    watch.until(IndexState::Ready).await;
    assert!(
        host.holds_a_server_for(&root, rust()).await,
        "the next use did not start a server again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_in_use_is_not_let_go() {
    // Given a Rust workspace whose index a definition request loaded
    let host = a_rust_host_letting_servers_go_after(A_SHORT_IDLE_LIMIT);
    let workspace = a_rust_workspace_calling_foo();
    let root = root_of(&workspace);
    host.asks_for_the_definition_of_foo_in(&root).await;
    let first = host.the_rust_server_at(&root).await;

    // When the root is used every 100 ms for over three idle limits
    for _ in 0..10 {
        tokio::time::sleep(A_USE_EVERY).await;
        host.asks_for_the_definition_of_foo_in(&root).await;
    }

    // Then the server that loaded it still serves it: it was never let go
    let still = host.the_rust_server_at(&root).await;
    assert!(
        Arc::ptr_eq(&first, &still),
        "a root in use was let go and started again"
    );
}
