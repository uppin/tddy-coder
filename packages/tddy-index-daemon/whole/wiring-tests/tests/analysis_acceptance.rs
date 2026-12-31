//! Whether a client can reach the analysis RPCs, over the real code analysis.
//!
//! The warm index is a `fake_lsp` server, not a real rust-analyzer.

use std::sync::Arc;
use std::time::Duration;

use prost::Message;
use tddy_index_daemon::{build_code_index_entry, CodeIndexPorts};
use tddy_index_daemon_interface::proto::code_index::{
    AnalyzeEvent, ComplexityRequest, ComplexityResponse, CoverageRequest, DuplicateTestsRequest,
    FunctionComplexity, ReportRequest, ReportResponse,
};
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspRegistry};
use tddy_task::TaskRegistry;

/// A host whose warm servers are the deterministic fake, launched with this crate's own handshake.
fn a_host_over_fake_language_servers() -> tddy_rpc::ServiceEntry {
    // Bazel: the toolchain's cargo and rustfmt on PATH for the apply's compile gate; a no-op under cargo.
    tddy_workspace_bins::toolchain::toolchain_on_path();
    let mut allow = LspAllowList::new();
    allow.allow(
        LanguageId::RUST,
        LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
            "CARGO_BIN_EXE_fake_lsp"
        )))
        .with_capabilities(tddy_code_restructuring::client_capabilities())
        .with_initialization_options(tddy_code_restructuring::server_settings()),
    );
    build_code_index_entry(CodeIndexPorts {
        fs: tddy_fs_testing::disk_fs(),
        git: tddy_workspace_bins::git_stub::git_program(),
        servers: LspRegistry::new(
            allow,
            Arc::new(TaskRegistry::new()),
            Duration::from_secs(60),
        ),
        analysis: Arc::new(tddy_code_analysis::WarmCodeAnalysis::new(
            tddy_fs_testing::disk_fs(),
        )),
        wait_heartbeat: tddy_code_restructuring::backends::rust::WAIT_HEARTBEAT,
    })
}

/// A git worktree holding one source file, at a path that is not the process directory.
fn a_workspace_holding(source: &str) -> tempfile::TempDir {
    let workspace = tempfile::tempdir().expect("a temporary workspace");
    tddy_workspace_bins::git_stub::command()
        .args(["init", "--quiet"])
        .current_dir(workspace.path())
        .status()
        .expect("git init");
    std::fs::create_dir_all(workspace.path().join("src")).expect("src");
    std::fs::write(workspace.path().join("src/lib.rs"), source).expect("a source file");
    workspace
}

/// Dispatch one unary request at the registered coordinate and decode its answer.
async fn unary_at<Req: Message, Res: Message + Default>(
    entry: &tddy_rpc::ServiceEntry,
    method: &str,
    request: Req,
) -> Result<Res, tddy_rpc::Status> {
    match entry
        .service
        .handle_rpc(entry.name, method, &a_message_carrying(request))
        .await
    {
        tddy_rpc::RpcResult::Unary(Ok(payload)) => {
            Ok(Res::decode(payload.as_slice()).expect("the answer decodes"))
        }
        tddy_rpc::RpcResult::Unary(Err(status)) => Err(status),
        tddy_rpc::RpcResult::ServerStream(_) => panic!("expected a unary answer from {method}"),
    }
}

/// An incoming request message with no transport metadata — nothing in this service dispatches on
/// the sender, so a test that invented an identity would be asserting on fiction.
fn a_message_carrying<Req: Message>(request: Req) -> tddy_rpc::RpcMessage {
    tddy_rpc::RpcMessage::new(
        request.encode_to_vec(),
        tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    )
}

/// Dispatch a server-streaming request at the registered coordinate and drain it.
async fn stream_at<Req: Message, Item: Message + Default>(
    entry: &tddy_rpc::ServiceEntry,
    method: &str,
    request: Req,
) -> Result<Vec<Item>, tddy_rpc::Status> {
    match entry
        .service
        .handle_rpc(entry.name, method, &a_message_carrying(request))
        .await
    {
        tddy_rpc::RpcResult::ServerStream(Ok(mut receiver)) => {
            let mut items = Vec::new();
            while let Some(next) = receiver.recv().await {
                items.push(Item::decode(next?.as_slice()).expect("a stream item decodes"));
            }
            Ok(items)
        }
        tddy_rpc::RpcResult::ServerStream(Err(status)) => Err(status),
        tddy_rpc::RpcResult::Unary(Err(status)) => Err(status),
        tddy_rpc::RpcResult::Unary(Ok(_)) => panic!("expected a stream from {method}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Analysis
//
// A real coverage capture is 55.8 minutes on this workspace and shells out to cargo and llvm-cov
// (`docs/dev/todo/2026-09-09-coverage-capture-writes-its-denominator-only-at-the-end.md`), and
// duplicate-tests detection is ~22 minutes. Neither is an acceptance test by this repo's own
// definition, so what these pin is that a client can *reach* each analysis RPC at the registered
// coordinate and that a refusal arrives in the class a caller can act on. `Complexity` is the one
// analysis operation cheap enough to answer for real, so it is answered for real.

/// One branching function, so a score of 2 means the source was walked rather than counted.
const A_BRANCHING_FUNCTION: &str = r#"pub fn classify(x: i32) -> &'static str {
    if x < 0 {
        "neg"
    } else {
        "pos"
    }
}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn scores_every_function_in_the_source_file_a_request_names() {
    // Given a workspace holding one branching function
    let workspace = a_workspace_holding(A_BRANCHING_FUNCTION);
    let entry = a_host_over_fake_language_servers();

    // When its complexity is asked for
    let scored: ComplexityResponse = unary_at(
        &entry,
        "Complexity",
        ComplexityRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            file: "src/lib.rs".to_string(),
        },
    )
    .await
    .expect("a source file this process can read scores");

    // Then the function comes back with the score its branches earn, at the line it is declared on
    assert_eq!(
        scored,
        ComplexityResponse {
            functions: vec![FunctionComplexity {
                name: "classify".to_string(),
                line: 1,
                complexity: 2,
            }],
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_to_score_a_file_that_is_not_parseable_rust() {
    // Given a file whose text no Rust parser accepts
    let workspace = a_workspace_holding("pub fn ((( {\n");
    let entry = a_host_over_fake_language_servers();

    // When its complexity is asked for
    let outcome = unary_at::<_, ComplexityResponse>(
        &entry,
        "Complexity",
        ComplexityRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            file: "src/lib.rs".to_string(),
        },
    )
    .await;

    // Then the refusal names what the request asked about, rather than reporting a broken server
    assert_eq!(
        outcome
            .expect_err("source that does not parse cannot be scored")
            .code(),
        tddy_rpc::Code::InvalidArgument
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_to_score_a_file_the_tree_does_not_hold() {
    // Given a workspace with no such file in it
    let workspace = a_workspace_holding(A_BRANCHING_FUNCTION);
    let entry = a_host_over_fake_language_servers();

    // When a file that is not there is asked about
    let outcome = unary_at::<_, ComplexityResponse>(
        &entry,
        "Complexity",
        ComplexityRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            file: "src/absent.rs".to_string(),
        },
    )
    .await;

    // Then the tree is named as the thing that is wrong, not the request
    assert_eq!(
        outcome
            .expect_err("a file that is not there is refused")
            .code(),
        tddy_rpc::Code::FailedPrecondition
    );
}

/// The refusal arrives before cargo is invoked — `capture_coverage` resolves the manifest first —
/// so this reaches the capture RPC without paying for a capture.
#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_coverage_capture_of_a_path_that_holds_no_crate() {
    // Given a tree with no Cargo.toml anywhere in it
    let workspace = a_workspace_holding(A_BRANCHING_FUNCTION);
    let entry = a_host_over_fake_language_servers();

    // When a capture of it is asked for
    let outcome = stream_at::<_, AnalyzeEvent>(
        &entry,
        "Coverage",
        CoverageRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            crate_path: ".".to_string(),
            coverage_dir: "coverage".to_string(),
        },
    )
    .await;

    // Then the refusal names the path the request chose, which is the only thing that can change
    assert_eq!(
        outcome.expect_err("there is nothing to instrument").code(),
        tddy_rpc::Code::InvalidArgument
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_report_before_any_coverage_has_been_captured() {
    // Given a workspace whose coverage directory holds no capture
    let workspace = a_workspace_holding(A_BRANCHING_FUNCTION);
    let entry = a_host_over_fake_language_servers();

    // When a report over it is asked for
    let outcome = unary_at::<_, ReportResponse>(
        &entry,
        "Report",
        ReportRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            coverage_dir: "coverage".to_string(),
            crate_path: ".".to_string(),
        },
    )
    .await;

    // Then the refusal says the state is missing — capture first — rather than blaming the request
    assert_eq!(
        outcome
            .expect_err("a report needs a capture to report on")
            .code(),
        tddy_rpc::Code::FailedPrecondition
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_duplicate_tests_before_any_coverage_has_been_captured() {
    // Given a workspace whose coverage directory holds no per-test artifacts
    let workspace = a_workspace_holding(A_BRANCHING_FUNCTION);
    let entry = a_host_over_fake_language_servers();

    // When duplicate tests are asked for
    let outcome = stream_at::<_, AnalyzeEvent>(
        &entry,
        "DuplicateTests",
        DuplicateTestsRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            coverage_dir: "coverage".to_string(),
            out_dir: "coverage/duplicate-tests".to_string(),
            min_signature: 5,
            subset_ratio: 0.5,
            include_test_sources: false,
        },
    )
    .await;

    // Then the refusal says the state is missing, in the same class a missing capture always is
    assert_eq!(
        outcome
            .expect_err("duplicate detection needs per-test artifacts")
            .code(),
        tddy_rpc::Code::FailedPrecondition
    );
}
