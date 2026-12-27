//! Runs a Rust test binary with every test in a process of its own.
//!
//!   test_runner <test program> [<libtest argument>...]

use std::os::unix::process::CommandExt as _;
use std::process::Command;

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let program = arguments.next().expect("usage: test_runner <test program> [<argument>...]");
    // TODO(process-per-test): implement; until then every program runs as it is.
    let error = Command::new(&program).args(arguments).exec();
    panic!("{}: {error}", program.to_string_lossy());
}
