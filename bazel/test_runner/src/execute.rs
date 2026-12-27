//! One process per test, and what each process's end means.
//!
//! Each test runs `<program> --exact <name> --nocapture` with its stdout and stderr in one temporary
//! file (in `TEST_TMPDIR` when Bazel set it): a child the test leaves behind holds no pipe open. With
//! `--nocapture` the file is followed while the process runs and its own words are printed as they
//! arrive. A test passes when its process ended with 0 and its own summary said `1 passed`.

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::report;
use crate::strip::Stripper;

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
    /// Why the process's end alone fails the test: `signal: 6 (SIGABRT)` or `reported no result`.
    pub status: Option<String>,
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
    let mut pending: Vec<String> = names.to_vec();
    let mut results = Vec::new();
    let mut running: Vec<Running> = Vec::new();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    loop {
        while running.len() < threads {
            let Some(name) = pending.pop() else { break };
            match Running::start(program, name, forward) {
                Ok(test) => running.push(test),
                Err(message) => {
                    stop(&mut running);
                    return Err(message);
                }
            }
        }
        for test in &mut running {
            test.look_at(&mut out, nocapture);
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
            let test = running.swap_remove(index);
            let result = test.finish(status, &mut out, nocapture);
            let line = report::result_line(&result.name, result.passed, result.should_panic);
            out.write_all(line.as_bytes())
                .map_err(|error| format!("the runner's own output: {error}"))?;
            out.flush()
                .map_err(|error| format!("the runner's own output: {error}"))?;
            results.push(result);
        }
        if running.is_empty() && pending.is_empty() {
            return Ok(results);
        }
        std::thread::sleep(POLL);
    }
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
    stripper: Stripper,
    /// Everything the child wrote, libtest's words included: its summary is read here.
    raw: String,
    /// What the test printed, libtest's words taken out.
    own: String,
    /// How much of `own` has been printed while the test runs (`--nocapture`).
    printed: usize,
    started: Instant,
    warned: bool,
}

impl Running {
    fn start(program: &OsStr, name: String, forward: Option<&str>) -> Result<Self, String> {
        let path = a_file_of(&name)?;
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
        command.arg("--exact").arg(&name).arg("--nocapture");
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
        let stripper = Stripper::new(&name);
        Ok(Self {
            name,
            child,
            output,
            path,
            stripper,
            raw: String::new(),
            own: String::new(),
            printed: 0,
            started: Instant::now(),
            warned: false,
        })
    }

    /// Follows the file while the process runs, prints what arrived (`--nocapture`), and names a
    /// test that has been running for over a minute, as libtest does.
    fn look_at(&mut self, out: &mut impl Write, nocapture: bool) {
        if let Err(error) = self.follow() {
            let _ = writeln!(out, "test_runner: {}: {error}", self.name);
        }
        if !self.warned && self.started.elapsed() >= RUNS_FOR_TOO_LONG {
            self.warned = true;
            let name = &self.name;
            let _ = writeln!(out, "test {name} has been running for over 60 seconds");
        }
        if nocapture && self.own.len() > self.printed {
            let bytes = self.own.as_bytes();
            let _ = out.write_all(&bytes[self.printed..]);
            let _ = out.flush();
            self.printed = self.own.len();
        }
    }

    fn finish(mut self, ended: ExitStatus, out: &mut impl Write, nocapture: bool) -> TestResult {
        if let Err(error) = self.follow() {
            let _ = writeln!(out, "test_runner: {}: {error}", self.name);
        }
        self.stripper.finish(&mut self.own);
        if nocapture && self.own.len() > self.printed {
            let bytes = self.own.as_bytes();
            let _ = out.write_all(&bytes[self.printed..]);
            let _ = out.flush();
        }
        let said_one_passed = one_passed(&self.raw);
        let passed = ended.code() == Some(0) && said_one_passed;
        let status = match ended.code() {
            Some(0) if !said_one_passed => Some("reported no result".to_owned()),
            // A signal: name it, as ExitStatus prints it.
            Some(_) => None,
            None => Some(ended.to_string()),
        };
        drop(self.output);
        let _ = std::fs::remove_file(&self.path);
        TestResult {
            name: self.name,
            passed,
            should_panic: self.stripper.should_panic(),
            output: self.own,
            status,
        }
    }

    /// What the child has written since the last look.
    fn follow(&mut self) -> std::io::Result<()> {
        let mut bytes = Vec::new();
        self.output.read_to_end(&mut bytes)?;
        if bytes.is_empty() {
            return Ok(());
        }
        let chunk = String::from_utf8_lossy(&bytes).into_owned();
        self.raw.push_str(&chunk);
        self.stripper.feed(&chunk, &mut self.own);
        Ok(())
    }
}

/// A file of this runner's own in `TEST_TMPDIR`, where Bazel's sandbox gives the test a directory of
/// its own, or in the system's temporary directory.
fn a_file_of(name: &str) -> Result<PathBuf, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::var_os("TEST_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    Ok(directory.join(format!("test_runner-{pid}-{number}-{name}.log")))
}

/// Whether the child's own summary said `1 passed`.
fn one_passed(raw: &str) -> bool {
    raw.lines()
        .filter_map(|line| line.strip_prefix("test result: "))
        .filter_map(|line| line.split_once('.'))
        .filter_map(|(_, counts)| {
            counts
                .split(';')
                .find_map(|count| count.trim().strip_suffix(" passed"))
        })
        .filter_map(|number| number.trim().parse::<usize>().ok())
        .any(|passed| passed == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_of_one_passed_says_so() {
        // Given
        let raw = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";

        // When / Then
        assert!(one_passed(raw));
    }

    #[test]
    fn a_summary_of_eleven_passed_is_not_one() {
        // Given
        let raw = "test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";

        // When / Then
        assert!(!one_passed(raw));
    }

    #[test]
    fn a_run_that_ended_before_its_summary_never_passed() {
        // Given
        let raw = "\nrunning 1 test\n";

        // When / Then
        assert!(!one_passed(raw));
    }
}
