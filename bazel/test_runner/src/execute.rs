//! One process per test, and what each process's end means.
//!
//! Each test runs `<program> --exact <name> --nocapture --test-threads=2` (why two: `strip.rs`) with its stdout and stderr in one temporary
//! file (in `TEST_TMPDIR` when Bazel set it): a child the test leaves behind holds no pipe open. With
//! `--nocapture` the file is followed while the process runs and its own words are printed as they
//! arrive. A test passes when its process ended with 0 and its own summary said `1 passed`.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::report;
use crate::strip::Words;

/// How often a running process is looked at: its output, its end, its age.
const POLL: Duration = Duration::from_millis(10);

/// When libtest would name a test that has not ended: say it too.
const RUNS_FOR_TOO_LONG: Duration = Duration::from_secs(60);

pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub should_panic: bool,
    /// What the test printed, libtest's own words taken out.
    pub output: String,
    /// What the test's own words cannot say: that its process ended without a result, or failed after it.
    pub ending: Option<String>,
}

/// Starts one process per test, as many at once as libtest would run threads, and reports each one
/// as it ends. `forward` is `--ignored` or `--include-ignored` when the selection carried it.
pub fn run_all(
    program: &OsStr,
    names: &[String],
    threads: usize,
    nocapture: bool,
    forward: Option<&str>,
) -> Result<Vec<TestResult>, String> {
    let mut pending: VecDeque<&String> = names.iter().collect();
    let mut results = Vec::new();
    let mut running: Vec<Running> = Vec::new();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    loop {
        while running.len() < threads {
            let Some(name) = pending.pop_front() else {
                break;
            };
            match Running::start(program, name.clone(), forward) {
                Ok(test) => running.push(test),
                Err(message) => {
                    stop(&mut running);
                    return Err(message);
                }
            }
        }
        for test in &mut running {
            if let Err(message) = test.look_at(&mut out, nocapture) {
                stop(&mut running);
                return Err(message);
            }
        }
        let mut index = 0;
        while index < running.len() {
            let ended = match running[index].child.try_wait() {
                Ok(ended) => ended,
                Err(error) => {
                    let name = running[index].name.clone();
                    stop(&mut running);
                    return Err(format!("{name}: {error}"));
                }
            };
            let Some(status) = ended else {
                index += 1;
                continue;
            };
            let ended = running
                .swap_remove(index)
                .finish(status, &mut out, nocapture)
                .and_then(|result| {
                    let line =
                        report::result_line(&result.name, result.passed, result.should_panic);
                    say(&mut out, &line)?;
                    Ok(result)
                });
            match ended {
                Ok(result) => results.push(result),
                Err(message) => {
                    stop(&mut running);
                    return Err(message);
                }
            }
        }
        if running.is_empty() && pending.is_empty() {
            return Ok(results);
        }
        std::thread::sleep(POLL);
    }
}

fn say(out: &mut impl Write, words: &str) -> Result<(), String> {
    out.write_all(words.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| format!("the runner's own output: {error}"))
}

/// The lines `<program> --exact <names>` prints for the ignored tests: it runs none of them and
/// names each with its reason.
pub fn ignored_lines(program: &OsStr, names: &[String]) -> Result<String, String> {
    let answer = Command::new(program)
        .arg("--exact")
        .args(names)
        .output()
        .map_err(|error| format!("{} --exact: {error}", program.to_string_lossy()))?;
    if !answer.status.success() {
        return Err(format!(
            "{} --exact {} failed: {}{}",
            program.to_string_lossy(),
            names.join(" "),
            String::from_utf8_lossy(&answer.stdout),
            String::from_utf8_lossy(&answer.stderr),
        ));
    }
    let printed = String::from_utf8_lossy(&answer.stdout).into_owned();
    let lines: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("test ") && line.contains(" ... ignored"))
        .collect();
    if lines.len() != names.len() {
        return Err(format!(
            "the suite named {} ignored test(s) where {} were listed:\n{printed}",
            lines.len(),
            names.len()
        ));
    }
    Ok(lines.into_iter().collect::<Vec<_>>().join("\n") + "\n")
}

/// Kills the children of a run that cannot go on: nothing is left to be waited for.
fn stop(running: &mut Vec<Running>) {
    for test in running {
        let _ = test.child.kill();
        let _ = test.child.wait();
    }
}

struct Running {
    name: String,
    child: Child,
    /// The file the child's stdout and stderr both go to, read from its beginning.
    output: File,
    path: PathBuf,
    words: Words,
    /// What the test printed, libtest's words taken out.
    own: String,
    /// How much of `own` has been printed while the test runs (`--nocapture`).
    printed: usize,
    started: Instant,
    warned: bool,
}

impl Running {
    fn start(program: &OsStr, name: String, forward: Option<&str>) -> Result<Self, String> {
        let path = a_new_file();
        // One file for stdout and stderr: they share the offset, so their words interleave as they
        // were written, and a child the test leaves behind holds no pipe open.
        let written = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .map_err(|error| format!("{path:?}: {error}"))?;
        let stdout = written
            .try_clone()
            .map_err(|error| format!("{path:?}: {error}"))?;
        let mut command = Command::new(program);
        command
            .arg("--exact")
            .arg(&name)
            .args(["--nocapture", "--test-threads=2"]);
        if let Some(flag) = forward {
            command.arg(flag);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(written));
        let child = command
            .spawn()
            .map_err(|error| format!("could not start {}: {error}", program.to_string_lossy()))?;
        let output = File::open(&path).map_err(|error| format!("{path:?}: {error}"))?;
        let words = Words::of(&name);
        Ok(Self {
            name,
            child,
            output,
            path,
            words,
            own: String::new(),
            printed: 0,
            started: Instant::now(),
            warned: false,
        })
    }

    /// Reads on while the process runs, prints what arrived (`--nocapture`), and names a test that has
    /// been running for over a minute, as libtest does.
    fn look_at(&mut self, out: &mut impl Write, nocapture: bool) -> Result<(), String> {
        self.read_on()?;
        if !self.warned && self.started.elapsed() >= RUNS_FOR_TOO_LONG {
            self.warned = true;
            let name = &self.name;
            say(
                out,
                &format!("test {name} has been running for over 60 seconds\n"),
            )?;
        }
        if nocapture {
            self.print_on(out)?;
        }
        Ok(())
    }

    fn finish(
        mut self,
        ended: ExitStatus,
        out: &mut impl Write,
        nocapture: bool,
    ) -> Result<TestResult, String> {
        self.read_on()?;
        self.words.finish(&mut self.own);
        if nocapture {
            self.print_on(out)?;
        }
        let ending = if !self.words.has_a_result() {
            Some(format!("the test reported no result ({ended})"))
        } else if self.words.passed() && !ended.success() {
            Some(format!(
                "the test passed, and then its process failed ({ended})"
            ))
        } else {
            None
        };
        std::fs::remove_file(&self.path).map_err(|error| format!("{:?}: {error}", self.path))?;
        Ok(TestResult {
            name: self.name,
            passed: ended.success() && self.words.passed(),
            should_panic: self.words.should_panic(),
            output: self.own,
            ending,
        })
    }

    /// Takes what the process has written since the last look.
    fn read_on(&mut self) -> Result<(), String> {
        let mut written = Vec::new();
        self.output
            .read_to_end(&mut written)
            .map_err(|error| format!("{:?}: {error}", self.path))?;
        self.words.take(&written, &mut self.own);
        Ok(())
    }

    /// Prints what the test has printed since the last time.
    fn print_on(&mut self, out: &mut impl Write) -> Result<(), String> {
        say(out, &self.own[self.printed..])?;
        self.printed = self.own.len();
        Ok(())
    }
}

/// A path for one test's output, in `TEST_TMPDIR`, where Bazel gives the target a directory of its own, or
/// in the system's temporary directory. A test's name can be longer than a file's may be, so it is no part.
fn a_new_file() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::var_os("TEST_TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    directory.join(format!("test_runner-{}-{number}.log", std::process::id()))
}
