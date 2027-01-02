//! How a streaming follower tells its sink that it is not receiving its file: the streams it opens
//! keep ending with nothing delivered while the file grows past the delivered byte (seen
//! 2027-01-01 on a Coder workspace: three hours of streams that ended at one byte, silently, while
//! the session's hook log grew by 13 MB), or the target cannot be asked at all.
//!
//! The follower counts the streams in a row that delivered nothing. At
//! [`STALL_AFTER_EMPTY_STREAMS`] it asks the file's size once: a file that grew past the delivered
//! byte is a stall, a target that does not answer is unreachable, and a file that did not grow is
//! a quiet log, which starts the count again. Each episode is told once, and its end — the next
//! line delivered — once.

use crate::log_follower::FollowHealth;

/// The streams in a row that deliver nothing before the follower looks whether its file grew.
pub const STALL_AFTER_EMPTY_STREAMS: u32 = 3;

/// The most bytes of a stream's stderr kept to say why it ended.
const STDERR_TAIL_BYTES: usize = 2048;

/// One follower's count of streams that delivered nothing, and whether it has told its sink.
#[derive(Debug, Default)]
pub(crate) struct StallWatch {
    empty_streams: u32,
    announced: bool,
}

/// What the follower should do after a stream that delivered nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AfterEmptyStream {
    /// Not enough streams in a row yet, or the episode was told already.
    KeepGoing,
    /// Ask the file's size: the count reached [`STALL_AFTER_EMPTY_STREAMS`].
    AskTheSize,
}

impl StallWatch {
    /// A stream ended having delivered nothing.
    pub(crate) fn empty_stream(&mut self) -> AfterEmptyStream {
        self.empty_streams += 1;
        if self.announced || self.empty_streams < STALL_AFTER_EMPTY_STREAMS {
            AfterEmptyStream::KeepGoing
        } else {
            AfterEmptyStream::AskTheSize
        }
    }

    /// The file's size, asked after [`AfterEmptyStream::AskTheSize`], or why it could not be
    /// asked: the health to tell the sink, if any. A file that did not grow is a quiet log.
    pub(crate) fn sized(
        &mut self,
        delivered: u64,
        size: Result<Option<u64>, String>,
        last_end: &str,
    ) -> Option<FollowHealth> {
        let health = match size {
            Ok(Some(size)) if size > delivered => FollowHealth::Stalled {
                at_byte: delivered,
                file_size: size,
                reason: last_end.to_string(),
            },
            Ok(_) => {
                self.empty_streams = 0;
                return None;
            }
            Err(reason) => FollowHealth::Unreachable {
                at_byte: delivered,
                reason,
            },
        };
        self.announced = true;
        Some(health)
    }

    /// A line was delivered: the [`FollowHealth::Resumed`] to tell first when an episode was told.
    pub(crate) fn delivered(&mut self, at_byte: u64) -> Option<FollowHealth> {
        self.empty_streams = 0;
        std::mem::take(&mut self.announced).then_some(FollowHealth::Resumed { at_byte })
    }

    /// Whether a stall or an unreachable target was told and has not ended yet.
    pub(crate) fn is_announced(&self) -> bool {
        self.announced
    }
}

/// Why a stream ended, as the follower's log and its [`FollowHealth::Stalled`] say it: the read's
/// end, the command's exit status when it is known, and the last of what it wrote on stderr.
#[must_use]
pub fn stream_end_reason(ended: &str, status: Option<i32>, stderr: &[u8]) -> String {
    let mut reason = ended.to_string();
    match status {
        Some(status) => reason.push_str(&format!(", exit status {status}")),
        None => reason.push_str(", exit status unknown"),
    }
    let stderr = String::from_utf8_lossy(stderr);
    let stderr = stderr.trim();
    if !stderr.is_empty() {
        let last = stderr.lines().last().unwrap_or_default().trim();
        reason.push_str(&format!(", stderr: {last}"));
    }
    reason
}

/// Read `stderr` to its end, keeping its last [`STDERR_TAIL_BYTES`]: a stream's stderr is drained
/// while its stdout is read, so a transport that writes to it never blocks on a full pipe.
pub(crate) async fn drain_tail(mut stderr: tddy_remote_shell::ShellOutput) -> Vec<u8> {
    use tokio::io::AsyncReadExt as _;
    let mut tail = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        match stderr.read(&mut chunk).await {
            Ok(0) | Err(_) => return tail,
            Ok(read) => {
                tail.extend_from_slice(&chunk[..read]);
                if tail.len() > STDERR_TAIL_BYTES {
                    tail.drain(..tail.len() - STDERR_TAIL_BYTES);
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
    fn a_stream_end_names_its_exit_status_and_the_last_line_of_its_stderr() {
        // When
        let reason = stream_end_reason(
            "end of stream",
            Some(255),
            b"Warning: version mismatch\nkex_exchange_identification: Connection closed by remote host\n",
        );

        // Then
        assert_eq!(
            reason,
            "end of stream, exit status 255, stderr: kex_exchange_identification: Connection \
             closed by remote host"
        );
    }

    #[test]
    fn a_quiet_log_is_no_stall_and_starts_the_count_again() {
        // Given three streams in a row that delivered nothing
        let mut watch = StallWatch::default();
        watch.empty_stream();
        watch.empty_stream();
        assert_eq!(watch.empty_stream(), AfterEmptyStream::AskTheSize);

        // When the log turns out not to have grown
        let health = watch.sized(4096, Ok(Some(4096)), "end of stream, exit status 0");

        // Then nothing is told, and the next empty stream counts from one
        assert_eq!(
            (health, watch.empty_stream()),
            (None, AfterEmptyStream::KeepGoing)
        );
    }
}
