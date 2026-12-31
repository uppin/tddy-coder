//! A capture is bounded: each tool by its timeout, the whole by its budget; and a tool's failure is
//! recorded, never the capture's (`#hard-stop` 2/5).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

mod support;

use std::time::{Duration, Instant};

use support::a_request;
use tddy_metrics::process_tree::ProcessReading;
use tddy_process_capture::api::ToolStatus;
use tddy_process_capture::{
    capture_tools, capture_with, read_summary, CaptureTool, ToolKind, PS_FILE,
};

/// A tool that never exits on its own: `tail -f /dev/null`.
fn a_tool_that_never_exits(name: &str) -> CaptureTool {
    CaptureTool {
        name: name.to_string(),
        file: format!("{name}.txt"),
        kind: ToolKind::Command {
            program: "tail".to_string(),
            args: vec!["-f".to_string(), "/dev/null".to_string()],
        },
    }
}

/// This test process's own reading: the tree the listing is made from.
fn this_process() -> Vec<ProcessReading> {
    vec![tddy_metrics::process_tree::read_process(std::process::id()).expect("read this process")]
}

#[tokio::test]
async fn a_tool_that_never_exits_is_cut_at_its_timeout_and_the_capture_still_finishes_within_budget(
) {
    // Given two tools that never exit, a one-second tool timeout and a budget of one and a half
    let out = tempfile::tempdir().unwrap();
    let mut request = a_request(std::process::id(), out.path());
    request.tool_timeout = Duration::from_secs(1);
    request.budget = Duration::from_millis(1500);

    // When the capture runs
    let started = Instant::now();
    let report = capture_with(
        request,
        vec![std::process::id()],
        vec![
            a_tool_that_never_exits("first"),
            a_tool_that_never_exits("second"),
        ],
    )
    .await
    .expect("the capture is written");

    // Then it finished near its budget, the first tool cut at its timeout and the second cut
    // or skipped when the budget ran out
    assert!(
        started.elapsed() < Duration::from_millis(1500) + Duration::from_secs(1),
        "the capture took {:?}",
        started.elapsed()
    );
    assert_eq!(report.tools[0].status, ToolStatus::TimedOut);
    assert!(
        matches!(
            report.tools[1].status,
            ToolStatus::TimedOut | ToolStatus::SkippedOverBudget
        ),
        "{:?}",
        report.tools[1]
    );
}

#[tokio::test]
async fn a_tool_that_fails_is_recorded_in_the_summary_with_its_error() {
    // Given a tool that exits 3 after writing its reason to stderr
    let out = tempfile::tempdir().unwrap();
    let failing = CaptureTool {
        name: "failing".to_string(),
        file: "failing.txt".to_string(),
        kind: ToolKind::Command {
            program: "sh".to_string(),
            args: vec![
                "-c".to_string(),
                "echo no rights to that process >&2; exit 3".to_string(),
            ],
        },
    };

    // When the capture runs it
    let report = capture_with(
        a_request(std::process::id(), out.path()),
        vec![std::process::id()],
        vec![failing],
    )
    .await
    .expect("a failing tool does not fail the capture");

    // Then the summary records its failure, with its stderr
    let summary = read_summary(&report.dir).expect("summary.json");
    match &summary.tools[0].status {
        ToolStatus::Failed(reason) => assert!(
            reason.contains("no rights to that process"),
            "the reason is {reason:?}"
        ),
        other => panic!("the failing tool is recorded as {other:?}"),
    }
}

#[tokio::test]
async fn the_tree_is_listed_even_when_a_slow_in_depth_tool_would_have_used_up_the_budget() {
    // Given an in-depth tool that never exits, and a budget that is exactly its own timeout:
    // were it to run first, nothing would be left for the tree
    let out = tempfile::tempdir().unwrap();
    let mut request = a_request(std::process::id(), out.path());
    request.tool_timeout = Duration::from_secs(2);
    request.budget = Duration::from_secs(2);
    let tree_pids = vec![std::process::id()];
    let tools = capture_tools(
        vec![a_tool_that_never_exits("deep")],
        &tree_pids,
        &this_process(),
    );

    // When the capture runs
    let report = capture_with(request, tree_pids, tools)
        .await
        .expect("the capture is written");

    // Then the tree was listed first, and it is the in-depth tool that the budget cut
    assert_eq!(report.tools[0].name, "ps", "{:?}", report.tools);
    assert_eq!(report.tools[0].status, ToolStatus::Ok, "{:?}", report.tools);
    let ps = std::fs::read_to_string(report.dir.join(PS_FILE)).expect("ps.txt");
    assert!(
        ps.lines()
            .any(|line| line.split_whitespace().next()
                == Some(std::process::id().to_string().as_str())),
        "no ps line for this process:\n{ps}"
    );
    assert_eq!(report.tools[1].name, "deep");
    assert_eq!(
        report.tools[1].status,
        ToolStatus::TimedOut,
        "{:?}",
        report.tools
    );
}

#[tokio::test]
async fn the_tree_is_listed_without_spawning_a_process_so_a_starved_host_cannot_time_it_out() {
    // Given a tool timeout of zero: no spawned program can finish inside it, which is what a host
    // so loaded that spawning takes seconds does to `ps`
    let out = tempfile::tempdir().unwrap();
    let mut request = a_request(std::process::id(), out.path());
    request.tool_timeout = Duration::ZERO;
    let tree_pids = vec![std::process::id()];
    let tools = capture_tools(Vec::new(), &tree_pids, &this_process());

    // When the capture runs
    let report = capture_with(request, tree_pids, tools)
        .await
        .expect("the capture is written");

    // Then the tree was still listed
    assert_eq!(report.tools[0].status, ToolStatus::Ok, "{:?}", report.tools);
    let listing = std::fs::read_to_string(report.dir.join(PS_FILE)).expect("ps.txt");
    assert!(
        listing
            .lines()
            .any(|line| line.split_whitespace().next()
                == Some(std::process::id().to_string().as_str())),
        "no line for this process:\n{listing}"
    );
}
