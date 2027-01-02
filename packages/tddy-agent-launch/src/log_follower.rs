//! Following a growing file through the remote-shell port: the byte-offset reader behind a
//! target session's hook log ([`crate::remote_hook_follower`], streamed) and an agent's own
//! transcript ([`crate::transcript_follower`], polled), on a target or — through `LocalShell` —
//! on this host.
//!
//! The streaming follower runs a `tail -c +<offset + 1>` of the file through
//! [`RemoteShell::exec_streamed`] and hands every whole line to a [`LineSink`], in file order. The
//! polling follower asks the file's size and reads only its new suffix with one-shot commands, for
//! a file its writer rewrites atomically (n2). Both offsets count the bytes of the lines they have
//! **delivered**, never the bytes read: a torn last line is read again whole on the next stream or
//! poll. That offset is kept in a [`FollowOffset`], which a follower that is to survive its own
//! replacement (a resume, a re-wire, a restarted daemon) persists, so the next one reads on from
//! the last delivered byte rather than from the file's start or its end.
//!
//! A pty (`coder ssh` always runs its command in one) would turn every `\n` the file holds into
//! `\r\n` on the stream (`onlcr`), and a follower counting stream bytes would then resume past what
//! it delivered. The command turns the pty's output processing off first (`stty -opost`), as the
//! Coder transport's one-shot commands do, so the stream is the file's bytes — and, should a pty
//! keep its processing anyway, a `\r\n` on the stream is counted as the file's one `\n`. Every file
//! followed is JSON lines, whose own lines never end in a raw `\r`. `tail`'s own
//! complaints are discarded too, because a transport that merges stderr into stdout would otherwise
//! put them on the stream as if the file held them.

pub(crate) mod offset;
pub mod stall;

use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::{RemoteShell, RemoteShellError, UnreachableKind};

use crate::follow_pacing::FollowOutcome;
use tokio::io::AsyncReadExt as _;

/// Quote `arg` as one single-quoted POSIX shell word (`'\''` for an embedded quote).
pub(crate) fn shell_quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', r"'\''"))
}

/// The longest line a follower holds while waiting for its newline: a followed file is untrusted,
/// and one that never writes a newline must not grow the daemon without bound. A longer line is
/// skipped — counted as read, never delivered — up to its newline.
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// The command that streams `path` from the byte `offset` on, and everything appended after it,
/// until `alive_while` is removed:
///
/// ```text
/// stty -opost 2>/dev/null; tail -c +<offset + 1> -f '<path>' 2>/dev/null & t=$!; (while [ -e '<alive_while>' ]; do sleep 1; done; kill "$t") >/dev/null 2>&1 & wait "$t"
/// ```
///
/// `tail -c +N` starts at the Nth byte, counted from one. `-F` instead of `-f` (`waits_for_file`)
/// keeps waiting for a file that does not exist yet — an agent's transcript appears with its first
/// prompt. Ending the follower's client does not end a remote command — ssh without a terminal
/// sends it no hang-up, and `tail -f` on a file nobody writes to never learns its reader is gone —
/// so a watch of its own ends the `tail` within a second of `alive_while`'s removal. The watch runs
/// in a background subshell, not in the shell that waits on `tail`, so it outlives that shell being
/// killed with its client. Paths are single-quoted for a POSIX shell.
#[must_use]
pub fn tail_command(path: &str, offset: u64, alive_while: &str, waits_for_file: bool) -> String {
    let file = shell_quote(path);
    let alive = shell_quote(alive_while);
    let follow = if waits_for_file { "-F" } else { "-f" };
    format!(
        "stty -opost 2>/dev/null; tail -c +{} {follow} {file} 2>/dev/null & t=$!; (while [ -e {alive} ]; do sleep 1; done; kill \"$t\") >/dev/null 2>&1 & wait \"$t\"",
        offset + 1
    )
}

pub use crate::log_follower::offset::FollowOffset;

/// How a streaming follower's reading of its file goes, told to its [`LineSink`] besides the
/// lines themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowHealth {
    /// The file's bytes from `from` up to `ends_at` were already written when the follower
    /// (re)started, or when it stopped receiving them: they are delivered, but late. Told before
    /// the first of them is.
    Backlog { from: u64, ends_at: u64 },
    /// [`stall::STALL_AFTER_EMPTY_STREAMS`] streams in a row delivered nothing while the file
    /// grew to `file_size`, past the delivered byte `at_byte`. `reason` is why the last stream
    /// ended ([`stall::stream_end_reason`]).
    Stalled {
        at_byte: u64,
        file_size: u64,
        reason: String,
    },
    /// The streams delivered nothing and the file's size could not be asked: the target does not
    /// answer.
    Unreachable { at_byte: u64, reason: String },
    /// After a [`Self::Stalled`] or [`Self::Unreachable`], a line is delivered again from
    /// `at_byte`. Told before that line is.
    Resumed { at_byte: u64 },
}

/// Where a followed file's lines go.
#[async_trait]
pub trait LineSink: Send + Sync {
    /// One whole line of the file, without its `\n` (nor a `\r` before it). `end_offset` is the
    /// byte just past its newline: the follower's offset once the line is delivered. Called once
    /// per line, in file order; the next is not delivered until this one returns.
    async fn line(&self, line: &[u8], end_offset: u64);

    /// How the streaming follower's reading goes. A sink that does not care hears nothing.
    async fn health(&self, _health: FollowHealth) {}
}

/// What a follower follows, and how its log lines name it.
#[derive(Debug, Clone)]
pub struct FollowedFile {
    /// The file's path on the shell's machine.
    pub path: String,
    /// The path whose removal ends the remote `tail` (see [`tail_command`]).
    pub alive_while: String,
    /// Whether the file may not exist yet when the follower starts (`tail -F`).
    pub waits_for_file: bool,
    /// What the file is, for the follower's log lines: "hook log", "transcript".
    pub label: &'static str,
}

/// The reader of one followed file, running until it is stopped.
pub struct FileFollower {
    task: Option<tokio::task::JoinHandle<()>>,
}

impl FileFollower {
    /// Start following `file` on `shell`'s machine from `offset`, delivering every whole line to
    /// `sink`. Must be called inside a tokio runtime.
    ///
    /// A stream that ends, or cannot be opened, is opened again after a back-off, from the byte the
    /// follower had delivered. Its start, each break and each reopen are logged with that byte.
    pub fn start(
        shell: Arc<dyn RemoteShell>,
        file: FollowedFile,
        offset: FollowOffset,
        sink: Arc<dyn LineSink>,
    ) -> Self {
        Self {
            task: Some(tokio::spawn(follow(shell, file, offset, sink))),
        }
    }

    /// Start polling `file` on `shell`'s machine from `offset`, delivering every whole line past
    /// it to `sink`: for a file its writer rewrites atomically (an agent's transcript, n2), where
    /// a `tail -F` would replay from the start. Must be called inside a tokio runtime.
    ///
    /// The file's size is asked for with one `wc` on each poll; grown, its new suffix
    /// is read with one `tail -c` and delivered. A file that does not exist yet (a transcript
    /// before its first prompt) reads as empty until it appears. `alive_while` is not watched: a
    /// poll is one-shot commands that exit at once, so nothing runs on past an abort.
    pub fn start_polling(
        shell: Arc<dyn RemoteShell>,
        file: FollowedFile,
        offset: FollowOffset,
        sink: Arc<dyn LineSink>,
    ) -> Self {
        Self {
            task: Some(tokio::spawn(follow_polling(shell, file, offset, sink))),
        }
    }

    /// Stop following at once, without waiting for the reader to be gone: a follower being replaced
    /// by another of the same file, which must not deliver beside it.
    pub fn abort(&self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }

    /// Stop following: the remote command is ended and nothing more is delivered. Returns once the
    /// reader is gone.
    pub async fn stop(mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            let _ = task.await;
        }
    }
}

/// Follow `file` until aborted: open its stream from the delivered offset, deliver its lines, and
/// when the stream ends open another from the byte delivered, after a back-off.
///
/// The bytes already in the file when the follower starts are told as a
/// [`FollowHealth::Backlog`]; streams that keep delivering nothing while the file grows, or a target
/// that cannot be asked, as [`FollowHealth::Stalled`] / [`FollowHealth::Unreachable`] (see
/// [`stall`]); and the bytes waiting when a stalled follower reopens as a backlog again.
async fn follow(
    shell: Arc<dyn RemoteShell>,
    file: FollowedFile,
    offset: FollowOffset,
    sink: Arc<dyn LineSink>,
) {
    let target = shell.address();
    let mut delivered = offset.load(&file.path);
    let mut pacing = crate::follow_pacing::FollowPacing::streaming();
    let mut stall = stall::StallWatch::default();
    log::info!(
        "following the {} {} on {target} from byte {delivered}",
        file.label,
        file.path
    );
    tell_the_backlog(shell.as_ref(), &file, delivered, &sink).await;
    let mut opened_before = false;
    loop {
        if opened_before {
            log::info!(
                "reopening the {} {} on {target} from byte {delivered}",
                file.label,
                file.path
            );
            if stall.is_announced() {
                tell_the_backlog(shell.as_ref(), &file, delivered, &sink).await;
            }
        }
        opened_before = true;
        let command = tail_command(
            &file.path,
            delivered,
            &file.alive_while,
            file.waits_for_file,
        );
        let reached = delivered;
        let (outcome, ended) = match shell.exec_streamed(&command).await {
            Ok(streamed) => {
                let ended = read_to_its_end(
                    streamed,
                    &mut delivered,
                    (&offset, &file.path),
                    &sink,
                    &mut stall,
                )
                .await;
                log::info!(
                    "the {} {} on {target} stopped streaming at byte {delivered}: {ended}",
                    file.label,
                    file.path
                );
                if delivered > reached {
                    (FollowOutcome::Delivered, ended)
                } else {
                    (
                        FollowOutcome::Unreachable(UnreachableKind::Transport),
                        ended,
                    )
                }
            }
            Err(error) => {
                log::warn!(
                    "the {} {} on {target} could not be followed from byte {delivered}: {error}",
                    file.label,
                    file.path
                );
                let ended = error.to_string();
                match error {
                    RemoteShellError::Unreachable { kind, .. } => {
                        (FollowOutcome::Unreachable(kind), ended)
                    }
                    _ => (
                        FollowOutcome::Unreachable(UnreachableKind::Transport),
                        ended,
                    ),
                }
            }
        };
        if delivered == reached && stall.empty_stream() == stall::AfterEmptyStream::AskTheSize {
            let size = file_size(shell.as_ref(), &file.path)
                .await
                .map_err(|error| error.to_string());
            if let Some(health) = stall.sized(delivered, size, &ended) {
                log::warn!(
                    "the {} {} on {target} is not being received: {health:?}",
                    file.label,
                    file.path
                );
                sink.health(health).await;
            }
        }
        let step = pacing.after(outcome);
        if let Some(line) = &step.log {
            log::info!("{line}");
        }
        tokio::time::sleep(step.delay).await;
    }
}

/// Tell `sink` the bytes of `file` past `delivered` that are already written, as a
/// [`FollowHealth::Backlog`]. A size that cannot be asked tells nothing: the stream reads them
/// anyway, as if they were new.
async fn tell_the_backlog(
    shell: &dyn RemoteShell,
    file: &FollowedFile,
    delivered: u64,
    sink: &Arc<dyn LineSink>,
) {
    if let Ok(Some(size)) = file_size(shell, &file.path).await {
        if size > delivered {
            log::info!(
                "the {} {} holds bytes {delivered}..{size} not delivered yet: they are a backlog",
                file.label,
                file.path
            );
            sink.health(FollowHealth::Backlog {
                from: delivered,
                ends_at: size,
            })
            .await;
        }
    }
}

/// How long a stream's exit status and the rest of its stderr are waited for once its stdout has
/// ended.
const STREAM_END_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Read one opened stream to its end, draining its stderr alongside, and say why it ended: the
/// read's end, the command's exit status and its stderr's last line.
async fn read_to_its_end(
    streamed: tddy_remote_shell::StreamedExec,
    delivered: &mut u64,
    offset: (&FollowOffset, &str),
    sink: &Arc<dyn LineSink>,
    stall: &mut stall::StallWatch,
) -> String {
    let tddy_remote_shell::StreamedExec {
        stdin,
        mut stdout,
        stderr,
        exit,
    } = streamed;
    // Drained by a task of its own, aborted with this read: an aborted follower leaves no reader
    // of the stream behind.
    let mut stderr = AbortedOnDrop(tokio::spawn(stall::drain_tail(stderr)));
    let ended = read_stream(&mut stdout, delivered, offset, sink, stall).await;
    let status = tokio::time::timeout(STREAM_END_WAIT, exit.wait())
        .await
        .ok()
        .and_then(Result::ok);
    let stderr_tail = match tokio::time::timeout(STREAM_END_WAIT, &mut stderr.0).await {
        Ok(Ok(tail)) => tail,
        _ => Vec::new(),
    };
    drop(stdin);
    stall::stream_end_reason(&ended, status, &stderr_tail)
}

/// A task aborted when its handle is dropped.
struct AbortedOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortedOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Poll `file` until aborted: grown, its new suffix is delivered; shrunk (a transcript never
/// shrinks), it is read from the start. A trailing partial line stays for the next poll.
async fn follow_polling(
    shell: Arc<dyn RemoteShell>,
    file: FollowedFile,
    offset: FollowOffset,
    sink: Arc<dyn LineSink>,
) {
    let target = shell.address();
    let mut delivered = offset.load(&file.path);
    let mut pacing = crate::follow_pacing::FollowPacing::polling();
    log::info!(
        "polling the {} {} on {target} from byte {delivered}",
        file.label,
        file.path
    );
    loop {
        let outcome = match file_size(shell.as_ref(), &file.path).await {
            Err(RemoteShellError::Unreachable { kind, .. }) => FollowOutcome::Unreachable(kind),
            Err(_) => FollowOutcome::Unreachable(UnreachableKind::Transport),
            Ok(Some(size)) if size < delivered => {
                log::warn!(
                    "the {} {} on {target} shrank from byte {delivered} to {size}: reading from the start",
                    file.label,
                    file.path
                );
                delivered = 0;
                FollowOutcome::Quiet
            }
            Ok(Some(size)) if size > delivered => {
                let before = delivered;
                match read_suffix(shell.as_ref(), &file.path, delivered).await {
                    Some(bytes) => {
                        deliver_whole_lines(&bytes, &mut delivered, (&offset, &file.path), &sink)
                            .await;
                        if delivered > before {
                            FollowOutcome::Delivered
                        } else {
                            FollowOutcome::Quiet
                        }
                    }
                    None => {
                        log::warn!(
                            "the {} {} on {target} could not be read from byte {delivered}",
                            file.label,
                            file.path
                        );
                        FollowOutcome::Unreachable(UnreachableKind::Transport)
                    }
                }
            }
            Ok(_) => FollowOutcome::Quiet,
        };
        let step = pacing.after(outcome);
        if let Some(line) = &step.log {
            log::info!("{line}");
        }
        tokio::time::sleep(step.delay).await;
    }
}

/// The size of `path` on `shell`'s machine in bytes: `Ok(None)` for a file that does not exist
/// yet or whose size cannot be parsed; `Err` when the target could not be asked.
async fn file_size(shell: &dyn RemoteShell, path: &str) -> Result<Option<u64>, RemoteShellError> {
    let output = shell
        .exec(tddy_remote_shell::ExecRequest::new(format!(
            "wc -c < {}",
            shell_quote(path)
        )))
        .await?;
    if output.status != 0 {
        return Ok(None);
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().parse().ok())
}

/// The bytes of `path` from `from` on, `None` when they cannot be read.
async fn read_suffix(shell: &dyn RemoteShell, path: &str, from: u64) -> Option<Vec<u8>> {
    let output = shell
        .exec(tddy_remote_shell::ExecRequest::new(format!(
            "tail -c +{} {}",
            from + 1,
            shell_quote(path)
        )))
        .await
        .ok()?;
    (output.status == 0).then_some(output.stdout)
}

/// Deliver every whole line `bytes` holds — all but a trailing partial one — advancing `delivered`
/// past each (a `\r` before a `\n` is a pty's, not the file's) and saving the offset.
async fn deliver_whole_lines(
    bytes: &[u8],
    delivered: &mut u64,
    (offset, followed): (&FollowOffset, &str),
    sink: &Arc<dyn LineSink>,
) {
    let mut start = 0usize;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'\n' {
            continue;
        }
        let mut line = &bytes[start..index];
        if line.last() == Some(&b'\r') {
            line = &line[..line.len() - 1];
        }
        *delivered += line.len() as u64 + 1;
        if line.len() > MAX_LINE_BYTES {
            log::warn!(
                "{followed}: the line ending at byte {delivered} is longer than {MAX_LINE_BYTES} bytes and is skipped"
            );
        } else {
            sink.line(line, *delivered).await;
        }
        offset.save(*delivered, followed);
        start = index + 1;
    }
}

/// Read one opened stream to its end, delivering every whole line it carries and advancing
/// `delivered` past each. A trailing partial line is dropped with the stream: the next stream
/// starts at its first byte. Returns why the stream ended, for the log.
async fn read_stream(
    stdout: &mut tddy_remote_shell::ShellOutput,
    delivered: &mut u64,
    (offset, followed): (&FollowOffset, &str),
    sink: &Arc<dyn LineSink>,
    stall: &mut stall::StallWatch,
) -> String {
    let mut pending: Vec<u8> = Vec::new();
    // Bytes of an over-long line already counted as read, skipped up to its newline.
    let mut skipping = false;
    let mut chunk = [0u8; 4096];
    loop {
        match stdout.read(&mut chunk).await {
            Ok(0) => return "end of stream".to_string(),
            Err(error) => return error.to_string(),
            Ok(read) => {
                // Only the bytes just read can hold a newline not seen yet: a long line is scanned
                // once, not once per read.
                let mut scan_from = pending.len();
                pending.extend_from_slice(&chunk[..read]);
                while let Some(found) = pending[scan_from..].iter().position(|byte| *byte == b'\n')
                {
                    let raw: Vec<u8> = pending.drain(..=scan_from + found).collect();
                    scan_from = 0;
                    let mut line = &raw[..raw.len() - 1];
                    if line.last() == Some(&b'\r') {
                        line = &line[..line.len() - 1];
                    }
                    if let Some(resumed) = stall.delivered(*delivered) {
                        log::info!("{followed}: receiving again from byte {delivered}");
                        sink.health(resumed).await;
                    }
                    // The line and its `\n`: a `\r` before it is a pty's, not the file's.
                    *delivered += line.len() as u64 + 1;
                    let too_long = line.len() > MAX_LINE_BYTES;
                    if too_long {
                        log::warn!(
                            "{followed}: the line ending at byte {delivered} is longer than \
                             {MAX_LINE_BYTES} bytes and is skipped"
                        );
                    }
                    if !std::mem::take(&mut skipping) && !too_long {
                        sink.line(line, *delivered).await;
                    }
                    offset.save(*delivered, followed);
                }
                if pending.len() > MAX_LINE_BYTES {
                    log::warn!(
                        "{followed}: a line past byte {delivered} is longer than {MAX_LINE_BYTES} \
                         bytes and is skipped"
                    );
                    *delivered += pending.len() as u64;
                    pending.clear();
                    skipping = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::log_follower::offset::FollowOffset;

    #[test]
    fn a_file_that_may_not_exist_yet_is_tailed_with_retry_until_its_watch_is_removed() {
        // Given a transcript that appears with the agent's first prompt, kept alive by the
        // session's hook log
        let transcript = "/home/dev/.cursor/projects/p/agent-transcripts/c/c.jsonl";
        let alive = "/home/dev/repo/.tddy/hooks.log";

        // When
        let command = tail_command(transcript, 120, alive, true);

        // Then
        assert_eq!(
            command,
            "stty -opost 2>/dev/null; \
             tail -c +121 -F '/home/dev/.cursor/projects/p/agent-transcripts/c/c.jsonl' 2>/dev/null & t=$!; \
             (while [ -e '/home/dev/repo/.tddy/hooks.log' ]; do sleep 1; done; kill \"$t\") >/dev/null 2>&1 & wait \"$t\""
        );
    }

    #[test]
    fn a_persisted_offset_is_read_back_by_the_next_follower() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("followers").join("transcript.offset");
        FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path.clone())
            .save(4711, "/t/c.jsonl");

        // When
        let next =
            FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path).load("/t/c.jsonl");

        // Then
        assert_eq!(next, 4711);
    }

    #[test]
    fn a_persisted_offset_of_another_file_starts_the_next_follower_at_the_first_byte() {
        // Given an offset counted in the transcript of the session's previous conversation
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.offset");
        FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path.clone())
            .save(4711, "/t/old-chat.jsonl");

        // When the follower of the new conversation's transcript starts
        let next = FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path)
            .load("/t/new-chat.jsonl");

        // Then
        assert_eq!(next, 0);
    }

    #[test]
    fn a_forgotten_offset_starts_the_next_follower_at_the_first_byte() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.offset");
        let offset = FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path.clone());
        offset.save(99, "/t/hooks.log");

        // When
        offset.forget();

        // Then
        assert_eq!(
            (
                offset.load("/t/hooks.log"),
                FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path)
                    .load("/t/hooks.log")
            ),
            (0, 0)
        );
    }

    #[test]
    fn an_unparsable_persisted_offset_reads_from_the_start() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.offset");
        std::fs::write(&path, "not a number\t/t/hooks.log").unwrap();

        // When
        let offset =
            FollowOffset::persisted_at_on(tddy_fs_testing::disk_fs(), path).load("/t/hooks.log");

        // Then
        assert_eq!(offset, 0);
    }
}
