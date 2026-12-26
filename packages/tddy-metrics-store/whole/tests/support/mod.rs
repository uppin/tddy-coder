//! Real process trees whose start and finish the test controls.
//!
//! A [`ProcessFamily`] is a `sh -c` script. It **reports** each pid it starts as a line on its
//! stdout (`report NAME VALUE`), and the test reads those lines with blocking reads, so it continues
//! the moment a process exists: no polling, no guessed wait. Every long-lived process in a script is
//! a `cat` reading the family's stdin (`exec 3<&0` keeps it reachable from background jobs, whose
//! own stdin a non-interactive sh points at `/dev/null`). [`ProcessFamily::finish`] — or dropping the
//! family — closes that stdin: every `cat` sees end-of-file and exits, the script's `wait` returns,
//! and the root is reaped. Nothing is killed and nothing waits on a clock.

#![allow(dead_code)] // each test binary uses its own subset

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Lines};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// A `sh -c` script whose processes live until the test closes their shared stdin.
pub struct ProcessFamily {
    root: Child,
    hold: Option<ChildStdin>,
    reports: Lines<BufReader<ChildStdout>>,
    seen: HashMap<String, u32>,
}

impl ProcessFamily {
    /// Run `script`. `report NAME VALUE` publishes a number [`Self::reported`] reads;
    /// `cat <&3 >/dev/null` is a process that runs until [`Self::finish`].
    pub fn spawn(script: &str) -> Self {
        let prelude = "exec 3<&0\nreport() { echo \"$1 $2\"; }\n";
        let mut root = Command::new("sh")
            .arg("-c")
            .arg(format!("{prelude}{script}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("sh spawns");
        let hold = root.stdin.take();
        let reports = BufReader::new(root.stdout.take().expect("piped stdout")).lines();
        Self {
            root,
            hold,
            reports,
            seen: HashMap::new(),
        }
    }

    pub fn root_pid(&self) -> u32 {
        self.root.id()
    }

    /// The number the script reported as `name` — read as soon as the script reports it.
    pub fn reported(&mut self, name: &str) -> u32 {
        while !self.seen.contains_key(name) {
            let line = self
                .reports
                .next()
                .unwrap_or_else(|| panic!("the script ended without reporting {name}"))
                .expect("a report line");
            let (reported, value) = line
                .split_once(' ')
                .unwrap_or_else(|| panic!("a report is `NAME VALUE`, got {line:?}"));
            let value = value.trim().parse().expect("a reported number");
            self.seen.insert(reported.to_string(), value);
        }
        self.seen[name]
    }

    /// Release every held process and reap the root.
    pub fn finish(mut self) {
        self.release();
    }

    fn release(&mut self) {
        drop(self.hold.take());
        let _ = self.root.wait();
    }
}

impl Drop for ProcessFamily {
    fn drop(&mut self) {
        self.release();
    }
}

/// Four processes: root → subshell → grandchild, root → child; the leaves are held `cat`s.
pub const FOUR_PROCESS_TREE: &str = r#"
( cat <&3 >/dev/null & report grandchild $!; wait ) &
report subshell $!
cat <&3 >/dev/null &
report child $!
wait
"#;

/// A sh that runs a CPU-bound child to completion (~0.4 s of CPU on an M-series Mac) and reaps it,
/// reports `done`, then holds.
pub const REAPED_CPU_CHILD: &str = r#"
awk 'BEGIN { for (i = 0; i < 10000000; i++) s += i; print s > "/dev/null" }'
report done 1
cat <&3 >/dev/null
"#;

/// A `cat` the test holds: it runs until [`release`] closes its stdin. `spawn` returns once the
/// child has exec'd, so it is already `cat`.
///
/// By absolute path: under the nix dev shell `cat` resolves to a symlink of the coreutils
/// multicall binary, whose `comm` reads `coreutils`.
pub fn a_held_child() -> Child {
    Command::new("/bin/cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("cat spawns")
}

/// Close a held child's stdin and reap it.
pub fn release(mut child: Child) {
    drop(child.stdin.take());
    child.wait().expect("the held child exits");
}

/// A pid no process holds: a child that has exited and been reaped.
pub fn a_reaped_pid() -> u32 {
    let mut child = Command::new("true").spawn().expect("true spawns");
    let pid = child.id();
    child.wait().expect("true exits");
    pid
}
