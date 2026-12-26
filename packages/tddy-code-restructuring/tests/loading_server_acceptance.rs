//! What the engine may conclude from a server that is still loading.
//!
//! rust-analyzer answers `documentSymbol` with `null` for a file it has not read in yet, which reads
//! exactly like a file that declares nothing. A move surveys the callers of what a module declares,
//! so believing that answer moves the module without re-pointing any of them. These suites drive
//! `fake_lsp` through a load the test ends itself, by creating a file.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_code_restructuring::backends::rust::{discard, RustBackend, SilenceBounds};
use tddy_code_restructuring::registry::{LanguageBackend, Workspace};
use tddy_code_restructuring::{client_capabilities, server_settings, Overlay, RestructureError};
use tddy_lsp::client::LspClient;
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspKey, LspRegistry};
use tddy_task::TaskRegistry;

/// How long a survey of a loading server is watched before the load is ended.
const WHILE_LOADING: Duration = Duration::from_secs(1);

/// How long a survey that has nothing left to wait for may take.
const AN_ANSWER: Duration = Duration::from_secs(10);

struct AFakeServer {
    client: Arc<LspClient>,
    /// Creating this file ends the server's load.
    loaded: PathBuf,
    /// Holds the server's task for as long as the test runs.
    _registry: LspRegistry,
}

impl AFakeServer {
    fn finishes_loading(&self) {
        std::fs::write(&self.loaded, "").expect("the load ends");
    }

    fn a_backend(&self) -> RustBackend {
        RustBackend::from_lsp_client(Arc::clone(&self.client), None, discard())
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
    let registry = LspRegistry::new(allow, TaskRegistry::new(), Duration::from_secs(60));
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
    tokio::time::timeout(AN_ANSWER, async {
        while server.client.server_status().is_none() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the fake server says it is loading");
    server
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
            fs: &tddy_fs::DiskFs,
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

    // When the callers of the module are asked for, and the load ends a while later
    let survey = surveying_the_callers_of_the_module(server.a_backend(), workspace.path());
    tokio::time::sleep(WHILE_LOADING).await;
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

    // When the callers of the module are asked for, and the load ends a while later
    let survey = surveying_the_callers_of_the_module(server.a_backend(), workspace.path());
    tokio::time::sleep(WHILE_LOADING).await;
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
