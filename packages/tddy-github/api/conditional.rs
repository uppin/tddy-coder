//! The conditional-read values and trait — what a quota-aware, conditional `GET` of the GitHub
//! REST API answers with — for the daemon's GitHub inbox (`#workqueue` 2/14) and the trunk watch.
//!
//! Every answer carries whether anything changed (`304` costs no quota), the ETag to send next
//! time, GitHub's `X-Poll-Interval`, and the rate-limit headers. The two transports that produce
//! these answers — a token over REST, and the host's `gh` login (`gh api -i`, where a `304` exits
//! non-zero and is still a success) — stay in `tddy-github`.

use std::sync::Arc;

use async_trait::async_trait;

use super::trunk_feed::{GhApi, TokenSource};

/// How GitHub is read conditionally: the two transports, each built for one credential.
pub trait ConditionalTransports: Send + Sync {
    /// [`GITHUB_API_BASE`] over REST, asking `token` on every read.
    fn over_rest(&self, token: TokenSource) -> Arc<dyn ConditionalRead>;
    /// The host's `gh` login.
    fn over_gh(&self, gh: Arc<dyn GhApi>) -> Arc<dyn ConditionalRead>;
}

/// The REST API root the daemon reads (github.com only — see the trunk watch's recorded gap).
pub const GITHUB_API_BASE: &str = "https://api.github.com";

/// `X-RateLimit-Remaining` and `X-RateLimit-Reset` as one answer reported them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    pub remaining: u32,
    /// Seconds since the epoch at which the window resets.
    pub reset_at_unix_s: u64,
}

/// What a conditional `GET` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionalAnswer {
    /// `304`: the ETag sent still names the current value.
    NotModified {
        poll_interval_ms: Option<u64>,
        rate_limit: Option<RateLimit>,
    },
    /// `2xx`: the current body, with the ETag to send next time.
    Modified {
        body: String,
        etag: Option<String>,
        poll_interval_ms: Option<u64>,
        rate_limit: Option<RateLimit>,
    },
}

impl ConditionalAnswer {
    /// The rate-limit headers of this answer, whichever kind it is.
    pub fn rate_limit(&self) -> Option<RateLimit> {
        match self {
            Self::NotModified { rate_limit, .. } | Self::Modified { rate_limit, .. } => *rate_limit,
        }
    }

    /// GitHub's `X-Poll-Interval`, in milliseconds, whichever kind it is.
    pub fn poll_interval_ms(&self) -> Option<u64> {
        match self {
            Self::NotModified {
                poll_interval_ms, ..
            }
            | Self::Modified {
                poll_interval_ms, ..
            } => *poll_interval_ms,
        }
    }
}

/// A read that did not produce an answer: transport failure, or a non-2xx/304 status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubReadError {
    /// The HTTP status, when one was received.
    pub status: Option<u16>,
    pub message: String,
    /// `Retry-After`, in seconds, when GitHub sent one (secondary rate limits).
    pub retry_after_s: Option<u64>,
    pub rate_limit: Option<RateLimit>,
}

/// A conditional `GET` against the GitHub REST API.
#[async_trait]
pub trait ConditionalRead: Send + Sync {
    /// `path` is relative to the API root and carries its query (`repos/o/n/pulls/1`).
    async fn get(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError>;
}
