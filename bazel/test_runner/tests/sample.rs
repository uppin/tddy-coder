//! The suite `process_per_test.rs` runs the runner over. Several of these tests go wrong on purpose.

use std::path::PathBuf;
use std::time::{Duration, Instant};

#[test]
fn passes() {}

#[test]
fn prints_and_passes() {
    println!("a line on stdout");
    eprintln!("a line on stderr");
}

#[test]
fn fails() {
    assert_eq!(2 + 2, 5, "the sum is off");
}

#[test]
#[should_panic(expected = "as announced")]
fn must_panic() {
    panic!("as announced");
}

#[test]
#[should_panic]
fn never_panics() {}

/// A line that is libtest's own word for a pass, and then the reason of the failure.
#[test]
fn says_ok_and_fails() {
    println!("ok");
    println!("test result: ok. 1 passed; as another suite said");
    panic!("after the ok");
}

#[test]
fn exits_with_three() {
    std::process::exit(3);
}

#[test]
#[ignore = "needs a printer"]
fn is_ignored() {}

/// Each of these two finds the variable unset only if the other did not run in the same process.
fn sets_the_variable_nobody_set_before() {
    assert_eq!(std::env::var_os("SAMPLE_VARIABLE"), None);
    std::env::set_var("SAMPLE_VARIABLE", "set");
}

#[test]
fn env_one() {
    sets_the_variable_nobody_set_before();
}

#[test]
fn env_two() {
    sets_the_variable_nobody_set_before();
}

#[test]
fn aborts() {
    std::process::abort();
}

#[test]
fn exits_early() {
    std::process::exit(0);
}

/// Leaves a child behind that holds this test's stdout and stderr open.
#[test]
fn leaves_a_child_running() {
    #[allow(clippy::zombie_processes)] // the point of the test: nobody waits for it
    std::process::Command::new("/bin/sh")
        .args(["-c", "sleep 20"])
        .spawn()
        .expect("a child");
}

fn directory() -> PathBuf {
    PathBuf::from(std::env::var_os("SAMPLE_DIRECTORY").expect("SAMPLE_DIRECTORY"))
}

fn waits_for(mark: &str, patience: Duration) {
    let deadline = Instant::now() + patience;
    while !directory().join(mark).exists() {
        assert!(Instant::now() < deadline, "{mark} never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Ends only after whoever reads its first line has left the mark `read`.
#[test]
fn prints_then_waits() {
    println!("read me while I run");
    waits_for("read", Duration::from_secs(10));
}

/// The first of the two to start passes only if the other starts before it ends.
fn meets(own: &str, other: &str) {
    std::fs::write(directory().join(own), "").expect("its own mark");
    waits_for(other, Duration::from_secs(2));
}

#[test]
fn meets_left() {
    meets("left", "right");
}

#[test]
fn meets_right() {
    meets("right", "left");
}
