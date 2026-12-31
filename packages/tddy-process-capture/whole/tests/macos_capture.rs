//! On macOS the root is captured in depth with `sample`, `footprint` and `vmmap` (`#hard-stop`
//! 2/5). CI runs Linux, so these run only locally; the changeset records each run.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

#![cfg(target_os = "macos")]

mod support;

use support::{a_request, read, StandInTree};
use tddy_metrics::OsProcesses;
use tddy_process_capture::api::ToolStatus;
use tddy_process_capture::capture_process;

#[tokio::test]
async fn a_macos_capture_records_sample_footprint_and_vmmap_of_the_root() {
    // Given a running root, of this test's own user
    let tree = StandInTree::start().await;
    let out = tempfile::tempdir().unwrap();

    // When it is captured
    let report = capture_process(a_request(tree.root_pid, out.path()), &OsProcesses)
        .await
        .expect("the capture is written");

    // Then each in-depth tool ran and wrote its file
    for name in ["sample", "footprint", "vmmap"] {
        let tool = report
            .tools
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("{name} did not run: {:?}", report.tools));
        assert_eq!(tool.status, ToolStatus::Ok, "{name}");
        assert!(
            !read(&report.dir, &tool.file).trim().is_empty(),
            "{name} wrote nothing"
        );
    }
}
