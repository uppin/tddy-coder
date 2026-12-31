//! On Linux the root is captured in depth from `/proc` (`#hard-stop` 2/5).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

#![cfg(target_os = "linux")]

mod support;

use support::{a_request, read, StandInTree};
use tddy_metrics::OsProcesses;
use tddy_process_capture::api::ToolStatus;
use tddy_process_capture::capture_process;

#[tokio::test]
async fn a_linux_capture_records_the_roots_status_stat_wchan_and_stack_and_each_threads() {
    // Given a running root
    let tree = StandInTree::start().await;
    let out = tempfile::tempdir().unwrap();

    // When it is captured
    let report = capture_process(a_request(tree.root_pid, out.path()), &OsProcesses)
        .await
        .expect("the capture is written");

    // Then the proc tool ran, and its file holds each of the root's files — or the error that
    // kept one from being read (stack needs privileges) — and its threads'
    let proc_tool = report
        .tools
        .iter()
        .find(|t| t.name == "proc")
        .expect("the proc tool ran");
    assert_eq!(proc_tool.status, ToolStatus::Ok);
    let text = read(&report.dir, &proc_tool.file);
    for section in ["status", "stat", "wchan", "stack"] {
        assert!(
            text.contains(&format!("/proc/{}/{section}", tree.root_pid)),
            "no {section} section:\n{text}"
        );
    }
    assert!(
        text.contains(&format!(
            "/proc/{}/task/{}/stat",
            tree.root_pid, tree.root_pid
        )),
        "no thread section:\n{text}"
    );
}
