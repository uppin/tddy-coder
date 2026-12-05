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

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// Remove `path`, a file that may already be gone; any other failure is logged under `what`.
pub(crate) fn remove_if_present(path: &std::path::Path, what: &str) {
    remove_if_present_on(&tddy_fs::DiskFs, path, what)
}

/// [`remove_if_present`] through the filesystem port.
pub(crate) fn remove_if_present_on(fs: &dyn tddy_fs::Fs, path: &std::path::Path, what: &str) {
    if let Err(error) = fs.remove_file(path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            log::warn!("removing {what} {}: {error}", path.display());
        }
    }
}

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

/// How far a follower has delivered a file: kept in memory, or persisted to a file of this host so
/// a follower that replaces it reads on from the same byte. A persisted offset names the file it
/// counts (`<offset>\t<path>`): a follower of another file — a session whose conversation changed —
/// reads that one from its first byte.
///
/// Clones share the offset: the one in memory, and the file.
#[derive(Debug, Clone)]
pub struct FollowOffset {
    fs: Arc<dyn tddy_fs::Fs>,
    in_memory: Arc<AtomicU64>,
    persisted: Option<PathBuf>,
}

impl Default for FollowOffset {
    fn default() -> Self {
        Self {
            fs: Arc::new(tddy_fs::DiskFs),
            in_memory: Arc::default(),
            persisted: None,
        }
    }
}

impl FollowOffset {
    /// An offset that starts at the file's first byte and lives as long as its follower.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// An offset persisted at `path` on this host: read when a follower starts, written after each
    /// delivered line. A missing or unreadable file is the file's first byte.
    #[must_use]
    pub fn persisted_at(path: PathBuf) -> Self {
        Self::persisted_at_on(Arc::new(tddy_fs::DiskFs), path)
    }

    /// [`FollowOffset::persisted_at`] through the filesystem port.
    #[must_use]
    pub fn persisted_at_on(fs: Arc<dyn tddy_fs::Fs>, path: PathBuf) -> Self {
        Self {
            fs,
            in_memory: Arc::default(),
            persisted: Some(path),
        }
    }

    /// The byte the next follower of `followed` starts at: the last delivered, persisted or not.
    pub fn load(&self, followed: &str) -> u64 {
        let Some(path) = &self.persisted else {
            return self.in_memory.load(Ordering::SeqCst);
        };
        match self.fs.read_to_string(path) {
            Ok(text) => match text.trim_end_matches('\n').split_once('\t') {
                Some((offset, counted)) if counted == followed => match offset.parse() {
                    Ok(offset) => offset,
                    Err(_) => {
                        log::warn!(
                            "follow offset {}: {offset:?} is not a byte offset; reading from the start",
                            path.display()
                        );
                        0
                    }
                },
                Some((_, counted)) => {
                    log::info!(
                        "follow offset {} counted {counted}, not {followed}: reading from the start",
                        path.display()
                    );
                    0
                }
                None => {
                    log::warn!(
                        "follow offset {}: {text:?} is not a byte offset; reading from the start",
                        path.display()
                    );
                    0
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => {
                log::warn!(
                    "follow offset {}: {error}; reading from the start",
                    path.display()
                );
                0
            }
        }
    }

    /// Record that every byte of `followed` before `offset` has been delivered. A persisted offset
    /// that cannot be written is logged: the follower keeps delivering, and only its replacement is
    /// affected.
    pub fn save(&self, offset: u64, followed: &str) {
        self.in_memory.store(offset, Ordering::SeqCst);
        let Some(path) = &self.persisted else {
            return;
        };
        if let Err(error) =
            write_atomically(&*self.fs, path, format!("{offset}\t{followed}").as_bytes())
        {
            log::warn!("follow offset {}: {error}", path.display());
        }
    }

    /// Forget the offset: the file it counted is gone, and a file created in its place is read from
    /// its first byte.
    pub fn forget(&self) {
        self.in_memory.store(0, Ordering::SeqCst);
        if let Some(path) = &self.persisted {
            remove_if_present_on(&*self.fs, path, "follow offset");
        }
    }
}

fn write_atomically(
    fs: &dyn tddy_fs::Fs,
    path: &std::path::Path,
    contents: &[u8],
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent)?;
    }
    let temporary = path.with_extension("offset.tmp");
    fs.write(&temporary, contents)?;
    fs.rename(&temporary, path)
}

/// Where a followed file's lines go.
#[async_trait]
pub trait LineSink: Send + Sync {
    /// One whole line of the file, without its `\n` (nor a `\r` before it). `end_offset` is the
    /// byte just past its newline: the follower's offset once the line is delivered. Called once
    /// per line, in file order; the next is not delivered until this one returns.
    async fn line(&self, line: &[u8], end_offset: u64);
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
async fn follow(
    shell: Arc<dyn RemoteShell>,
    file: FollowedFile,
    offset: FollowOffset,
    sink: Arc<dyn LineSink>,
) {
    let target = shell.address();
    let mut delivered = offset.load(&file.path);
    let mut pacing = crate::follow_pacing::FollowPacing::streaming();
    log::info!(
        "following the {} {} on {target} from byte {delivered}",
        file.label,
        file.path
    );
    let mut opened_before = false;
    loop {
        if opened_before {
            log::info!(
                "reopening the {} {} on {target} from byte {delivered}",
                file.label,
                file.path
            );
        }
        opened_before = true;
        let command = tail_command(
            &file.path,
            delivered,
            &file.alive_while,
            file.waits_for_file,
        );
        let reached = delivered;
        let outcome = match shell.exec_streamed(&command).await {
            Ok(mut streamed) => {
                let ended =
                    read_stream(&mut streamed, &mut delivered, (&offset, &file.path), &sink).await;
                log::info!(
                    "the {} {} on {target} stopped streaming at byte {delivered}: {ended}",
                    file.label,
                    file.path
                );
                if delivered > reached {
                    FollowOutcome::Delivered
                } else {
                    FollowOutcome::Unreachable(UnreachableKind::Transport)
                }
            }
            Err(error) => {
                log::warn!(
                    "the {} {} on {target} could not be followed from byte {delivered}: {error}",
                    file.label,
                    file.path
                );
                match error {
                    RemoteShellError::Unreachable { kind, .. } => FollowOutcome::Unreachable(kind),
                    _ => FollowOutcome::Unreachable(UnreachableKind::Transport),
                }
            }
        };
        let step = pacing.after(outcome);
        if let Some(line) = &step.log {
            log::info!("{line}");
        }
        tokio::time::sleep(step.delay).await;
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
    streamed: &mut tddy_remote_shell::StreamedExec,
    delivered: &mut u64,
    (offset, followed): (&FollowOffset, &str),
    sink: &Arc<dyn LineSink>,
) -> String {
    let mut pending: Vec<u8> = Vec::new();
    // Bytes of an over-long line already counted as read, skipped up to its newline.
    let mut skipping = false;
    let mut chunk = [0u8; 4096];
    loop {
        match streamed.stdout.read(&mut chunk).await {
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
        FollowOffset::persisted_at(path.clone()).save(4711, "/t/c.jsonl");

        // When
        let next = FollowOffset::persisted_at(path).load("/t/c.jsonl");

        // Then
        assert_eq!(next, 4711);
    }

    #[test]
    fn a_persisted_offset_of_another_file_starts_the_next_follower_at_the_first_byte() {
        // Given an offset counted in the transcript of the session's previous conversation
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.offset");
        FollowOffset::persisted_at(path.clone()).save(4711, "/t/old-chat.jsonl");

        // When the follower of the new conversation's transcript starts
        let next = FollowOffset::persisted_at(path).load("/t/new-chat.jsonl");

        // Then
        assert_eq!(next, 0);
    }

    #[test]
    fn a_forgotten_offset_starts_the_next_follower_at_the_first_byte() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.offset");
        let offset = FollowOffset::persisted_at(path.clone());
        offset.save(99, "/t/hooks.log");

        // When
        offset.forget();

        // Then
        assert_eq!(
            (
                offset.load("/t/hooks.log"),
                FollowOffset::persisted_at(path).load("/t/hooks.log")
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
        let offset = FollowOffset::persisted_at(path).load("/t/hooks.log");

        // Then
        assert_eq!(offset, 0);
    }
}
