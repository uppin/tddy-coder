//! What the engine may conclude from a server that is still loading.
//!
//! rust-analyzer answers `documentSymbol` with `null` for a file it has not read in yet, which reads
//! exactly like a file that declares nothing. A move surveys the callers of what a module declares,
//! so believing that answer moves the module without re-pointing any of them. These suites drive
//! `fake_lsp` through a load the test ends itself, by creating a file.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_code_restructuring::backends::rust::{ProgressSink, RustBackend, SilenceBounds};
use tddy_code_restructuring::registry::{LanguageBackend, Workspace};
use tddy_code_restructuring::{
    client_capabilities, server_settings, ItemPath, Overlay, RefactorOp, Resolution,
    RestructureError,
};
use tddy_lsp::client::LspClient;
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspKey, LspRegistry};
use tddy_task_contract::MemTasks;

/// How long a survey that has nothing left to wait for may take.
const AN_ANSWER: Duration = Duration::from_secs(10);

/// How often a backend under test says what it is waiting for, so that a test learns it is waiting.
const A_SHORT_HEARTBEAT: Duration = Duration::from_millis(20);

/// What the backends over one server have said while they worked.
#[derive(Clone, Default)]
struct Narration(Arc<Mutex<Vec<String>>>);

impl Narration {
    fn sink(&self) -> ProgressSink {
        let lines = Arc::clone(&self.0);
        Arc::new(move |line: &str| lines.lock().unwrap().push(line.to_string()))
    }

    /// Whether a wait in `stage` has said that the server is still loading.
    fn says_it_waits_on_a_load_in(&self, stage: &str) -> bool {
        self.0
            .lock()
            .unwrap()
            .iter()
            .any(|line| line.contains(stage) && line.contains("is still loading"))
    }
}

struct AFakeServer {
    client: Arc<LspClient>,
    /// Creating this file ends the server's load.
    loaded: PathBuf,
    narration: Narration,
    /// Holds the server's task for as long as the test runs.
    _registry: LspRegistry,
}

impl AFakeServer {
    fn finishes_loading(&self) {
        std::fs::write(&self.loaded, "").expect("the load ends");
    }

    /// Starts a second load on a server that has finished its first.
    fn edits_the_manifest(&self) {
        std::fs::write(self.loaded.with_extension("edited"), "").expect("the edit is signalled");
    }

    fn finishes_reloading(&self) {
        std::fs::write(self.loaded.with_extension("reloaded"), "").expect("the reload ends");
    }

    fn a_backend(&self) -> RustBackend {
        RustBackend::from_lsp_client(
            Arc::clone(&self.client),
            None,
            self.narration.sink(),
            tddy_fs_testing::disk_fs(),
        )
        .with_wait_heartbeat(A_SHORT_HEARTBEAT)
    }

    /// Until a backend says it is waiting out the server's load in `stage`, or `work` has ended
    /// without doing so, which the test then reports.
    async fn until_it_waits_on_the_load<T>(&self, stage: &str, work: &tokio::task::JoinHandle<T>) {
        tokio::time::timeout(AN_ANSWER, async {
            while !work.is_finished() && !self.narration.says_it_waits_on_a_load_in(stage) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("nothing was said about waiting in `{stage}`"));
    }

    /// The server exits with a request unanswered, as one that panics does.
    async fn dies(&self) {
        let _ = self
            .client
            .request_raw("tddy/dies", serde_json::Value::Null)
            .await;
    }
}

/// `fake_lsp` over `root`, given `args` and reporting references under `root`.
async fn a_server(root: &Path, args: &[&str]) -> AFakeServer {
    let mut spec = LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )))
    .with_capabilities(client_capabilities())
    .with_initialization_options(server_settings());
    spec.args = args.iter().map(|arg| arg.to_string()).collect();
    spec.args.push("--answers-in-its-workspace".to_string());
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, spec);
    let registry = LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60));
    let service = registry
        .get_or_spawn(LspKey {
            root: root.to_path_buf(),
            language: LanguageId::RUST,
        })
        .await
        .expect("the fake language server starts");
    AFakeServer {
        client: Arc::clone(&service.client),
        loaded: root.join("loaded"),
        narration: Narration::default(),
        _registry: registry,
    }
}

/// A server that has said it is loading, outlines nothing until it has, and then does what `after`
/// says.
async fn a_server_still_loading(root: &Path, after: &[&str]) -> AFakeServer {
    let loaded = root.join("loaded").display().to_string();
    let mut args = vec![
        "--loads-crate-graph-on-signal",
        loaded.as_str(),
        "--outlines-nothing-while-loading",
    ];
    args.extend_from_slice(after);
    let server = a_server(root, &args).await;
    until_it_says_it_is_loading(&server).await;
    server
}

/// A server that has said it is loading, outlines what it has parsed all the same, as
/// rust-analyzer does once it has read a file in, and then does what `after` says.
async fn a_loading_server_that_outlines(root: &Path, after: &[&str]) -> AFakeServer {
    let loaded = root.join("loaded").display().to_string();
    let mut args = vec!["--loads-crate-graph-on-signal", loaded.as_str()];
    args.extend_from_slice(after);
    let server = a_server(root, &args).await;
    until_it_says_it_is_loading(&server).await;
    server
}

async fn until_it_says_it_is_loading(server: &AFakeServer) {
    until_it_says_it_is(server, Load::UnderWay).await;
}

#[derive(Clone, Copy)]
enum Load {
    UnderWay,
    Over,
}

/// Wait until the server's latest status reports the load as `expected`.
async fn until_it_says_it_is(server: &AFakeServer, expected: Load) {
    let quiescent = matches!(expected, Load::Over);
    tokio::time::timeout(AN_ANSWER, async {
        while server
            .client
            .server_status()
            .and_then(|status| status.pointer("/params/quiescent")?.as_bool())
            != Some(quiescent)
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the fake server reports its load");
}

/// A module declaring `foo` where the fake server outlines it, and a file naming it where the fake
/// server reports the reference.
fn a_workspace_with_a_caller_of_foo() -> tempfile::TempDir {
    let workspace = tempfile::tempdir().expect("a temporary workspace");
    let src = workspace.path().join("src");
    std::fs::create_dir_all(&src).expect("src");
    let module = format!("{}fn foo() -> u32 {{\n    1\n}}\n", "\n".repeat(10));
    std::fs::write(src.join("lib.rs"), module).expect("the module");
    let caller = format!("{}    foo();\n", "\n".repeat(20));
    std::fs::write(src.join("main.rs"), caller).expect("the caller");
    workspace
}

/// Ask which files outside `src/lib.rs` name what it declares, the survey a move of it starts with:
/// `(item, referring file)` for each.
fn surveying_the_callers_of_the_module(
    mut backend: RustBackend,
    root: &Path,
) -> tokio::task::JoinHandle<Result<Vec<(String, String)>, RestructureError>> {
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let overlay = Overlay::new();
        let workspace = Workspace {
            root: &root,
            overlay: &overlay,
            fs: &tddy_fs_testing::DiskFs,
        };
        let declared = backend
            .module_references()
            .expect("the Rust backend surveys references")
            .outside_references(&workspace, "src/lib.rs")?;
        Ok(declared
            .into_iter()
            .flat_map(|item| {
                let name = item.item;
                item.referenced_at
                    .into_iter()
                    .map(move |reference| (name.clone(), reference.path))
            })
            .collect())
    })
}

async fn the_end_of(
    survey: tokio::task::JoinHandle<Result<Vec<(String, String)>, RestructureError>>,
) -> Result<Vec<(String, String)>, RestructureError> {
    tokio::time::timeout(AN_ANSWER, survey)
        .await
        .expect("the survey ends")
        .expect("the blocking half joins")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_survey_waits_out_a_server_that_outlines_nothing_while_loading() {
    // Given a server still loading its workspace
    let workspace = a_workspace_with_a_caller_of_foo();
    let server = a_server_still_loading(workspace.path(), &[]).await;

    // When the callers of the module are asked for, and the load ends once that is being waited out
    let survey = surveying_the_callers_of_the_module(server.a_backend(), workspace.path());
    server
        .until_it_waits_on_the_load("the outline of src/lib.rs", &survey)
        .await;
    let answered_while_loading = survey.is_finished();
    server.finishes_loading();
    let callers = the_end_of(survey).await;

    // Then it answered only once the server had loaded, and it names the caller
    assert!(
        !answered_while_loading,
        "the module was surveyed as declaring nothing while the server was still loading"
    );
    assert_eq!(
        callers.expect("the survey answers"),
        vec![("foo".to_string(), "src/main.rs".to_string())]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_module_that_declares_nothing_is_surveyed_once_the_server_has_loaded() {
    // Given a loading server that, once loaded, finds nothing declared in the module
    let workspace = a_workspace_with_a_caller_of_foo();
    let server = a_server_still_loading(workspace.path(), &["--outlines-nothing"]).await;

    // When the callers of the module are asked for, and the load ends once that is being waited out
    let survey = surveying_the_callers_of_the_module(server.a_backend(), workspace.path());
    server
        .until_it_waits_on_the_load("the outline of src/lib.rs", &survey)
        .await;
    let answered_while_loading = survey.is_finished();
    server.finishes_loading();
    let callers = the_end_of(survey).await;

    // Then it waited for the load, and then took the empty outline for the answer
    assert!(
        !answered_while_loading,
        "the survey did not wait for the load"
    );
    assert_eq!(callers.expect("the survey answers"), Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_reports_no_loading_is_believed_when_it_outlines_nothing() {
    // Given a server that never says whether it is loading, and outlines nothing
    let workspace = a_workspace_with_a_caller_of_foo();
    let server = a_server(workspace.path(), &["--outlines-nothing"]).await;

    // When the callers of the module are asked for
    let survey = surveying_the_callers_of_the_module(server.a_backend(), workspace.path());
    let callers = the_end_of(survey).await;

    // Then there is nothing to wait for
    assert_eq!(callers.expect("the survey answers"), Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_survey_of_a_server_gone_silent_while_loading_says_it_never_loaded() {
    // Given a server that says it is loading and then nothing new, and a short bound on that silence
    let workspace = a_workspace_with_a_caller_of_foo();
    let server = a_server_still_loading(workspace.path(), &[]).await;
    let backend = server.a_backend().with_silence_bounds(SilenceBounds {
        loading: Duration::from_millis(500),
        ..SilenceBounds::default()
    });

    // When the callers of the module are asked for
    let refusal = the_end_of(surveying_the_callers_of_the_module(
        backend,
        workspace.path(),
    ))
    .await
    .expect_err("an unknown answer is refused");

    // Then the refusal is that the load stalled, not an empty survey
    assert!(
        matches!(refusal, RestructureError::ServerStalled { .. }),
        "expected the load to be reported as stalled, got: {refusal}"
    );
}

/// The `textDocument/didOpen` and `didClose` notifications the server has received for
/// `src/lib.rs`, in order.
async fn document_sync_of_the_module(server: &AFakeServer) -> Vec<String> {
    let log = server
        .client
        .request_raw("tddy/documentSyncLog", serde_json::Value::Null)
        .await
        .expect("the fake server replays what it received");
    log.as_object()
        .expect("a log per document")
        .iter()
        .filter(|(uri, _)| uri.ends_with("/src/lib.rs"))
        .flat_map(|(_, entries)| entries.as_array().expect("the entries").clone())
        .map(|entry| entry["method"].as_str().expect("a method").to_string())
        .collect()
}

/// Resolve `fixture::foo` in `src/lib.rs`, which opens the file, reads its outline and closes it.
fn resolving_an_item_of_the_module(
    mut backend: RustBackend,
) -> tokio::task::JoinHandle<Result<(), RestructureError>> {
    tokio::task::spawn_blocking(move || {
        backend
            .item_resolver()
            .expect("the Rust backend resolves items")
            .resolve_item("src/lib.rs", &ItemPath::parse("fixture::foo")?)
            .map(|_| ())
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_document_gone_from_disk_is_closed_only_once_the_server_has_loaded() {
    // Given a loading server that outlines the file, which leaves the disk as it does so
    let workspace = a_workspace_with_a_caller_of_foo();
    std::fs::write(
        workspace.path().join("Cargo.toml"),
        "[package]\nname = \"fixture\"\n",
    )
    .expect("the manifest");
    let loaded = workspace.path().join("loaded").display().to_string();
    let server = a_server(
        workspace.path(),
        &[
            "--loads-crate-graph-on-signal",
            loaded.as_str(),
            "--removes-the-document-it-outlines",
        ],
    )
    .await;
    until_it_says_it_is_loading(&server).await;

    // When an item of the file is resolved, and the load ends once the close is being held
    let resolution = resolving_an_item_of_the_module(server.a_backend());
    server
        .until_it_waits_on_the_load("before closing", &resolution)
        .await;
    let sent_while_loading = document_sync_of_the_module(&server).await;
    server.finishes_loading();
    tokio::time::timeout(AN_ANSWER, resolution)
        .await
        .expect("the resolution ends")
        .expect("the blocking half joins")
        .expect("the item resolves");

    // Then the close was held until the load ended, and sent
    assert_eq!(sent_while_loading, ["textDocument/didOpen"]);
    assert_eq!(
        document_sync_of_the_module(&server).await,
        ["textDocument/didOpen", "textDocument/didClose"]
    );
}

/// A rename of `foo`, anchored on its name where [`a_workspace_declaring_foo`] puts it.
fn a_rename_of_foo() -> RefactorOp {
    serde_json::from_str(
        r#"{"op":"rename_symbol","anchor":{"kind":"range","file":"src/lib.rs",
            "start":{"line":11,"col":8},"end":{"line":11,"col":11}},"name":"bar"}"#,
    )
    .expect("a rename parses")
}

/// `pub fn foo` on line 11, where the fake server outlines it.
fn a_workspace_declaring_foo() -> tempfile::TempDir {
    let workspace = tempfile::tempdir().expect("a temporary workspace");
    let src = workspace.path().join("src");
    std::fs::create_dir_all(&src).expect("src");
    let module = format!("{}pub fn foo() -> u32 {{\n    1\n}}\n", "\n".repeat(10));
    std::fs::write(src.join("lib.rs"), module).expect("the module");
    workspace
}

/// The backend comes back with what the rename ended with, for the next one.
type Renaming = tokio::task::JoinHandle<(RustBackend, Result<Resolution, RestructureError>)>;

fn renaming_foo(mut backend: RustBackend, root: &Path) -> Renaming {
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let overlay = Overlay::new();
        let workspace = Workspace {
            root: &root,
            overlay: &overlay,
            fs: &tddy_fs_testing::DiskFs,
        };
        let outcome = backend.resolve(&a_rename_of_foo(), &workspace);
        (backend, outcome)
    })
}

async fn the_end_of_the_rename(
    rename: Renaming,
) -> (RustBackend, Result<Resolution, RestructureError>) {
    tokio::time::timeout(AN_ANSWER, rename)
        .await
        .expect("the rename ends")
        .expect("the blocking half joins")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_asks_a_loading_server_for_no_type_until_it_has_loaded() {
    // Given a loading server that cannot rename once it has been asked for a type while loading
    let workspace = a_workspace_declaring_foo();
    let server = a_loading_server_that_outlines(
        workspace.path(),
        &["--answers-rename", "--poisons-a-query-asked-while-loading"],
    )
    .await;

    // When a function is renamed, and the load ends once that is being waited out
    let rename = renaming_foo(server.a_backend(), workspace.path());
    server
        .until_it_waits_on_the_load("warming the crate index", &rename)
        .await;
    server.finishes_loading();
    let (_backend, outcome) = the_end_of_the_rename(rename).await;

    // Then the server renamed it
    outcome.expect("the rename resolves");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_document_opened_during_the_load_leaves_the_server_able_to_rename_in_it() {
    // Given a loading server that cancels its own work on the documents it is given when priming
    // ends, unless its client turned priming off
    let workspace = a_workspace_declaring_foo();
    let server = a_loading_server_that_outlines(
        workspace.path(),
        &[
            "--answers-rename",
            "--cancels-its-diagnostics-when-priming-ends",
        ],
    )
    .await;

    // When a function is renamed, and the load ends once that is being waited out
    let rename = renaming_foo(server.a_backend(), workspace.path());
    server
        .until_it_waits_on_the_load("warming the crate index", &rename)
        .await;
    server.finishes_loading();
    let (_backend, outcome) = the_end_of_the_rename(rename).await;

    // Then the server renamed it
    outcome.expect("the rename resolves");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_after_a_manifest_edit_asks_for_no_type_until_the_server_has_reloaded() {
    // Given a backend that has renamed once, on a server since gone loading again
    let workspace = a_workspace_declaring_foo();
    let server = a_loading_server_that_outlines(
        workspace.path(),
        &["--answers-rename", "--poisons-a-query-asked-while-loading"],
    )
    .await;
    server.finishes_loading();
    until_it_says_it_is(&server, Load::Over).await;
    let (backend, first) =
        the_end_of_the_rename(renaming_foo(server.a_backend(), workspace.path())).await;
    first.expect("the first rename resolves");
    server.edits_the_manifest();
    until_it_says_it_is(&server, Load::UnderWay).await;

    // When the function is renamed again, and the reload ends once that is being waited out
    let rename = renaming_foo(backend, workspace.path());
    server
        .until_it_waits_on_the_load("type inference", &rename)
        .await;
    server.finishes_reloading();
    let (_backend, outcome) = the_end_of_the_rename(rename).await;

    // Then the server renamed it
    outcome.expect("the second rename resolves");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_the_server_drops_to_reload_is_asked_again_only_once_it_has_reloaded() {
    // Given a loaded server that starts a reload instead of answering its first rename
    let workspace = a_workspace_declaring_foo();
    let server = a_loading_server_that_outlines(
        workspace.path(),
        &[
            "--answers-rename",
            "--poisons-a-query-asked-while-loading",
            "--reloads-instead-of-answering-its-first-rename",
        ],
    )
    .await;
    server.finishes_loading();
    until_it_says_it_is(&server, Load::Over).await;

    // When a function is renamed, and the reload ends once that is being waited out
    let rename = renaming_foo(server.a_backend(), workspace.path());
    server
        .until_it_waits_on_the_load("before asking textDocument/rename", &rename)
        .await;
    server.finishes_reloading();
    let (_backend, outcome) = the_end_of_the_rename(rename).await;

    // Then the server renamed it
    outcome.expect("the rename resolves");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_waiting_out_the_load_of_a_server_that_exits_is_refused_with_its_exit() {
    // Given a rename waiting out a server's load, with a bound on silence far past this test's
    let workspace = a_workspace_declaring_foo();
    let server = a_loading_server_that_outlines(workspace.path(), &["--answers-rename"]).await;
    let backend = server.a_backend().with_silence_bounds(SilenceBounds {
        loading: AN_ANSWER * 3,
        ..SilenceBounds::default()
    });
    let rename = renaming_foo(backend, workspace.path());
    server
        .until_it_waits_on_the_load("warming the crate index", &rename)
        .await;

    // When the server exits
    server.dies().await;
    let (_backend, outcome) = the_end_of_the_rename(rename).await;

    // Then the rename is refused as the server's defect, saying how it ended
    let refusal = outcome.expect_err("nothing will answer");
    assert!(
        matches!(&refusal, RestructureError::ServerDefect(said) if said.contains("exit status: 101")),
        "{refusal}"
    );
}
