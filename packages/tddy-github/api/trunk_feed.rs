//! The trunk-feed values and traits: watching a repository's trunk branch for new commits,
//! cheaply (`#orchestra` 5/9).
//!
//! [`TrunkFeed`] reads the branch's newest commits **conditionally**: it sends the ETag of its last
//! answer, and a `304 Not Modified` costs nothing against the rate limit and changes nothing. The
//! daemon's feed is the GitHub inbox's `InboxTrunkFeed` (`tddy-github-inbox`), which reads through
//! the conditional-read transports of `tddy-github` — REST with the project's account token, or
//! `gh api -i` as the session's OS user ([`GhApi`]).
//!
//! The polling rule itself — [`TrunkPoller`] — is a step with no loop and no clock of its own, so
//! every rule is testable with a hand clock; it lives with its only user, `tddy-session-activity`'s
//! trunk watch:
//!
//! - the first answer is the baseline: nothing that was already on the trunk is reported;
//! - after that, each new commit is reported once, oldest first; a tip the last answer does not
//!   descend from is reported as a rewrite;
//! - the next poll waits out the answer's `X-Poll-Interval` (default [`DEFAULT_POLL_INTERVAL_MS`]);
//!   after a failed read, at least [`ERROR_BACKOFF_MS`];
//! - every [`SWEEP_EVERY_MS`] the read is unconditional, for anything a cached answer hid.

use async_trait::async_trait;
use std::sync::Arc;

/// The wait between polls when GitHub names none.
pub const DEFAULT_POLL_INTERVAL_MS: u64 = 60_000;
/// The least wait after a failed read.
pub const ERROR_BACKOFF_MS: u64 = 60_000;
/// How often a poll ignores its ETag.
pub const SWEEP_EVERY_MS: u64 = 15 * 60_000;

/// `owner/name` of a GitHub repository.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RepoSlug {
    pub owner: String,
    pub name: String,
}

/// One commit on the trunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrunkCommit {
    pub sha: String,
    pub author: String,
    /// The first line of its message.
    pub subject: String,
    pub committed_at_unix_ms: u64,
    /// Its first parent's sha; empty for a root commit.
    pub parent: String,
}

/// A conditional read's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conditional<T> {
    /// Nothing changed since the ETag sent.
    NotModified { poll_interval_ms: Option<u64> },
    /// The current value, with the ETag to send next time.
    Modified {
        value: T,
        etag: Option<String>,
        poll_interval_ms: Option<u64>,
    },
}

/// Why a trunk read failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrunkReadError(pub String);

impl std::fmt::Display for TrunkReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the trunk could not be read: {}", self.0)
    }
}

impl std::error::Error for TrunkReadError {}

/// The trunk's newest commits, newest first, read conditionally on `etag`.
#[async_trait]
pub trait TrunkFeed: Send + Sync {
    async fn newest_commits(
        &self,
        repo: &RepoSlug,
        branch: &str,
        etag: Option<&str>,
    ) -> Result<Conditional<Vec<TrunkCommit>>, TrunkReadError>;
}

/// Where a REST reader (the `RestConditionalRead` transport) reads its GitHub token from, once per
/// read: a token rotated in the vault is used from the next read on, and one revoked fails that
/// read.
pub type TokenSource = Arc<dyn Fn() -> Result<String, TrunkReadError> + Send + Sync>;

/// What `gh api -i` printed and how it exited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhApiOutput {
    /// The status line, headers, a blank line, then the body.
    pub stdout: String,
    pub exit_code: i32,
}

/// Runs `gh api -i <path>` as the session's OS user, with `If-None-Match: <etag>` when given.
#[async_trait]
pub trait GhApi: Send + Sync {
    async fn api_with_headers(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<GhApiOutput, TrunkReadError>;
}

/// The commits array of `GET /repos/{o}/{r}/commits`, newest first as GitHub sends it.
pub fn parse_commits(body: &str) -> Result<Vec<TrunkCommit>, TrunkReadError> {
    let json: serde_json::Value =
        serde_json::from_str(body).map_err(|e| TrunkReadError(format!("not JSON: {e}")))?;
    let items = json
        .as_array()
        .ok_or_else(|| TrunkReadError("the commits answer is not an array".to_string()))?;
    items.iter().map(parse_commit).collect()
}

fn parse_commit(item: &serde_json::Value) -> Result<TrunkCommit, TrunkReadError> {
    let text = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_str()).map(str::to_string);
    let sha =
        text(item.get("sha")).ok_or_else(|| TrunkReadError("a commit has no sha".to_string()))?;
    let commit = item.get("commit");
    let message = text(commit.and_then(|c| c.get("message"))).unwrap_or_default();
    let author = commit.and_then(|c| c.get("author"));
    Ok(TrunkCommit {
        sha,
        author: text(author.and_then(|a| a.get("name"))).unwrap_or_default(),
        subject: message.lines().next().unwrap_or_default().to_string(),
        committed_at_unix_ms: text(author.and_then(|a| a.get("date")))
            .and_then(|d| rfc3339_to_unix_ms(&d))
            .unwrap_or(0),
        parent: text(
            item.get("parents")
                .and_then(|p| p.get(0))
                .and_then(|p| p.get("sha")),
        )
        .unwrap_or_default(),
    })
}

/// `2026-11-21T10:00:00Z` (UTC, as GitHub prints it) to unix milliseconds.
fn rfc3339_to_unix_ms(date: &str) -> Option<u64> {
    let (d, t) = date.trim_end_matches('Z').split_once('T')?;
    let mut dp = d.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, day) = (dp.next()??, dp.next()??, dp.next()??);
    let mut tp = t.split(':').map(|n| n.parse::<i64>().ok());
    let (hh, mm, ss) = (tp.next()??, tp.next()??, tp.next()??);
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(((days * 24 + hh) * 60 + mm) * 60 + ss)
        .ok()
        .map(|s| s * 1000)
}
