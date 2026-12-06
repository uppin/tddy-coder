//! Real process trees for tests: a `sh` script whose processes report their pids through files, so
//! a test reads exact pids and never sleeps for a guessed time.

#![allow(dead_code)] // each test binary uses its own subset

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

static NEXT_FAMILY: AtomicU32 = AtomicU32::new(0);

/// How long a script may take to report: the first exec of a fresh process on macOS has been seen
/// to take ~2.4 s on a loaded host, and the awk loop some scripts run costs ~0.5 s of CPU.
const REPORT_TIMEOUT: Duration = Duration::from_secs(10);

/// A `sh -c` script in its own process group, killed as a group when dropped.
pub struct ProcessFamily {
    root: Child,
    dir: PathBuf,
}

impl ProcessFamily {
    /// Run `script`. It may call `report NAME VALUE` to publish a pid (or a readiness mark) that
    /// [`Self::reported`] waits for.
    pub fn spawn(script: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tddy-process-family-{}-{}",
            std::process::id(),
            NEXT_FAMILY.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("the family's report directory");
        let prelude = r#"report() { echo "$2" > "$DIR/$1.tmp" && mv "$DIR/$1.tmp" "$DIR/$1"; }"#;
        let root = Command::new("sh")
            .arg("-c")
            .arg(format!("{prelude}\n{script}"))
            .env("DIR", &dir)
            .process_group(0)
            .spawn()
            .expect("sh spawns");
        Self { root, dir }
    }

    pub fn root_pid(&self) -> u32 {
        self.root.id()
    }

    /// The number the script reported as `name`, once it has.
    pub fn reported(&self, name: &str) -> u32 {
        let path = self.dir.join(name);
        let deadline = Instant::now() + REPORT_TIMEOUT;
        loop {
            if let Ok(text) = std::fs::read_to_string(&path) {
                return text.trim().parse().expect("a reported number");
            }
            assert!(
                Instant::now() < deadline,
                "the script never reported {name}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for ProcessFamily {
    fn drop(&mut self) {
        let group = format!("-{}", self.root.id());
        let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        let _ = self.root.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A sh whose subshell runs a grandchild, beside a direct child — four processes:
/// root → subshell → grandchild (`sleep 31`), root → child (`sleep 32`).
pub const FOUR_PROCESS_TREE: &str = r#"
( sleep 31 & report grandchild $!; wait ) &
report subshell $!
sleep 32 &
report child $!
wait
"#;

/// A sh that runs a CPU-bound child to completion (~0.4 s on an M-series Mac), reaps it, reports
/// `done`, and waits.
pub const REAPED_CPU_CHILD: &str = r#"
awk 'BEGIN { for (i = 0; i < 10000000; i++) s += i; print s > "/dev/null" }'
report done 1
sleep 30
"#;

/// A pid no process holds: a child that has exited and been reaped.
pub fn a_reaped_pid() -> u32 {
    let mut child = Command::new("true").spawn().expect("true spawns");
    let pid = child.id();
    child.wait().expect("true exits");
    pid
}
