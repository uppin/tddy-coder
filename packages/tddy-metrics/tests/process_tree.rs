//! Any process by pid, and the tree under a set of roots: who each process's parent is, what it is
//! called, and the memory and CPU the tree adds up to — including the CPU of children it reaped.

mod support;

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::process::Command;

use support::{a_reaped_pid, ProcessFamily, FOUR_PROCESS_TREE, REAPED_CPU_CHILD};
use tddy_metrics::process_tree::{read_process, ProcessReading, ProcessTree};

fn a_reading(pid: u32, footprint_bytes: u64) -> ProcessReading {
    ProcessReading {
        pid,
        ppid: 1,
        command: format!("p{pid}"),
        resident_bytes: 0,
        footprint_bytes,
        cpu_seconds: 0.0,
        reaped_children_cpu_seconds: 0.0,
    }
}

fn parent_links(tree: &ProcessTree) -> BTreeSet<(u32, u32)> {
    tree.processes()
        .iter()
        .map(|process| (process.pid, process.ppid))
        .collect()
}

#[test]
fn reading_a_child_names_its_parent_and_command() {
    // Given — `spawn` returns once the child has exec'd, so it is already `sleep`
    let mut child = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("sleep spawns");

    // When
    let reading = read_process(child.id());
    child.kill().expect("kill");
    child.wait().expect("reap");

    // Then
    let reading = reading.expect("a live child is readable");
    assert_eq!(
        (reading.pid, reading.ppid, reading.command.as_str()),
        (child.id(), std::process::id(), "sleep")
    );
}

#[test]
fn a_live_process_has_resident_memory_and_a_footprint() {
    // Given
    let mut child = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("sleep spawns");

    // When
    let reading = read_process(child.id());
    child.kill().expect("kill");
    child.wait().expect("reap");

    // Then — how many pages the kernel keeps for `sleep` is the kernel's choice; only "some" is ours
    let reading = reading.expect("a live child is readable");
    assert!(
        reading.resident_bytes > 0 && reading.footprint_bytes > 0,
        "a running process holds memory: {reading:?}"
    );
}

#[test]
fn reading_a_reaped_pid_is_not_found() {
    // Given
    let gone = a_reaped_pid();

    // When
    let read = read_process(gone);

    // Then
    assert_eq!(read.map_err(|error| error.kind()), Err(ErrorKind::NotFound));
}

#[cfg(target_os = "macos")]
#[test]
fn reading_a_process_of_another_user_is_permission_denied() {
    // Given launchd, pid 1, owned by root — these tests run unprivileged

    // When
    let read = read_process(1);

    // Then
    assert_eq!(
        read.map_err(|error| error.kind()),
        Err(ErrorKind::PermissionDenied)
    );
}

#[test]
fn the_cpu_time_of_a_reaped_child_is_read_on_its_parent() {
    // Given a sh that ran a CPU-bound awk to completion and reaped it
    let family = ProcessFamily::spawn(REAPED_CPU_CHILD);
    family.reported("done");

    // When
    let reading = read_process(family.root_pid()).expect("the sh is readable");

    // Then — CPU time is measured, not chosen: the awk loop costs ~0.4 s on an M-series Mac, and the
    // sh only forked and waited
    assert!(
        reading.reaped_children_cpu_seconds >= 0.1 && reading.cpu_seconds < 0.1,
        "the child's time is the parent's reaped-children time: {reading:?}"
    );
}

#[test]
fn a_walk_lists_every_descendant_with_its_parent() {
    // Given
    let family = ProcessFamily::spawn(FOUR_PROCESS_TREE);
    let (root, subshell, grandchild, child) = (
        family.root_pid(),
        family.reported("subshell"),
        family.reported("grandchild"),
        family.reported("child"),
    );

    // When
    let tree = ProcessTree::walk(&[root]).expect("the tree is walked");

    // Then
    assert_eq!(
        parent_links(&tree),
        BTreeSet::from([
            (root, std::process::id()),
            (subshell, root),
            (grandchild, subshell),
            (child, root),
        ])
    );
}

#[test]
fn a_root_inside_another_roots_tree_is_counted_once() {
    // Given
    let family = ProcessFamily::spawn(FOUR_PROCESS_TREE);
    let subshell = family.reported("subshell");
    family.reported("grandchild");
    family.reported("child");

    // When
    let tree = ProcessTree::walk(&[family.root_pid(), subshell]).expect("the tree is walked");

    // Then
    assert_eq!(tree.process_count(), 4);
}

#[test]
fn a_walk_whose_root_has_exited_is_not_found() {
    // Given
    let gone = a_reaped_pid();

    // When
    let walked = ProcessTree::walk(&[gone]);

    // Then
    assert_eq!(
        walked.map_err(|error| error.kind()),
        Err(ErrorKind::NotFound)
    );
}

#[test]
fn totals_sum_every_reading_including_reaped_children_cpu() {
    // Given
    let tree = ProcessTree::from_readings(vec![
        ProcessReading {
            resident_bytes: 1_000,
            footprint_bytes: 4_000,
            cpu_seconds: 0.5,
            reaped_children_cpu_seconds: 1.25,
            ..a_reading(10, 0)
        },
        ProcessReading {
            resident_bytes: 2_000,
            footprint_bytes: 8_000,
            cpu_seconds: 2.0,
            reaped_children_cpu_seconds: 0.25,
            ..a_reading(11, 0)
        },
    ]);

    // When
    let totals = (
        tree.resident_bytes(),
        tree.footprint_bytes(),
        tree.cpu_seconds(),
        tree.process_count(),
    );

    // Then
    assert_eq!(totals, (3_000, 12_000, 4.0, 2));
}

#[test]
fn the_largest_by_footprint_come_first_and_ties_go_to_the_lower_pid() {
    // Given
    let tree = ProcessTree::from_readings(vec![
        a_reading(30, 100),
        a_reading(20, 300),
        a_reading(40, 50),
        a_reading(10, 300),
    ]);

    // When
    let largest: Vec<u32> = tree
        .largest_by_footprint(3)
        .into_iter()
        .map(|process| process.pid)
        .collect();

    // Then
    assert_eq!(largest, vec![10, 20, 30]);
}

#[test]
fn asking_for_more_of_the_largest_than_the_tree_holds_answers_the_whole_tree() {
    // Given
    let tree = ProcessTree::from_readings(vec![a_reading(1, 10), a_reading(2, 20)]);

    // When
    let largest: Vec<u32> = tree
        .largest_by_footprint(5)
        .into_iter()
        .map(|process| process.pid)
        .collect();

    // Then
    assert_eq!(largest, vec![2, 1]);
}
