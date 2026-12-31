//! The tree is captured shallowly: one `ps` line per process (`#hard-stop` 2/5).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

mod support;

use support::{a_request, read, StandInTree};
use tddy_metrics::OsProcesses;
use tddy_process_capture::api::ToolStatus;
use tddy_process_capture::{capture_process, read_summary, PS_FILE};

#[tokio::test]
async fn every_process_of_the_tree_has_a_ps_line() {
    // Given a running root with one child
    let tree = StandInTree::start().await;
    let out = tempfile::tempdir().unwrap();

    // When the root is captured
    let report = capture_process(a_request(tree.root_pid, out.path()), &OsProcesses)
        .await
        .expect("the capture is written");

    // Then the tree lists both, root first, and ps has a line for each
    assert_eq!(report.tree_pids.first(), Some(&tree.root_pid));
    assert!(report.tree_pids.contains(&tree.child_pid));
    let ps = read(&report.dir, PS_FILE);
    for pid in [tree.root_pid, tree.child_pid] {
        assert!(
            ps.lines()
                .any(|line| line.split_whitespace().next() == Some(&pid.to_string())),
            "no ps line for {pid}:\n{ps}\ntools: {:?}",
            report.tools
        );
    }
    let ps_tool = report
        .tools
        .iter()
        .find(|t| t.name == "ps")
        .expect("ps ran");
    assert_eq!(ps_tool.status, ToolStatus::Ok);

    // And the summary on disk is the report
    assert_eq!(read_summary(&report.dir).expect("summary.json"), report);
}

#[tokio::test]
async fn a_capture_is_written_to_a_directory_named_for_its_time_and_trigger() {
    // Given a running root
    let tree = StandInTree::start().await;
    let out = tempfile::tempdir().unwrap();

    // When it is captured
    let report = capture_process(a_request(tree.root_pid, out.path()), &OsProcesses)
        .await
        .expect("the capture is written");

    // Then its directory sits in the parent, named <UTC time>-stop-grace-expired
    assert_eq!(report.dir.parent(), Some(out.path()));
    let name = report
        .dir
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert!(name.ends_with("-stop-grace-expired"), "{name}");
    assert!(name.starts_with("20"), "named for its UTC time: {name}");
}
