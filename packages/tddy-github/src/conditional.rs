//! The conditional-read values and trait live in the crate's interface
//! ([`tddy_github_api::api::conditional`]); this path is kept so existing callers keep working.
//! The two transports that produce the answers are the implementation: a token over REST, and the
//! host's `gh` login (`gh api -i`, where a `304` exits non-zero and is still a success).

use std::sync::Arc;

use async_trait::async_trait;

pub use tddy_github_api::api::conditional::{
    ConditionalAnswer, ConditionalRead, ConditionalTransports, GithubReadError, RateLimit,
    GITHUB_API_BASE,
};
use tddy_github_api::api::trunk_feed::{GhApi, TokenSource};

/// The two real transports.
pub struct GithubConditionalTransports;

impl ConditionalTransports for GithubConditionalTransports {
    fn over_rest(&self, token: TokenSource) -> Arc<dyn ConditionalRead> {
        Arc::new(RestConditionalRead::new(GITHUB_API_BASE, token))
    }

    fn over_gh(&self, gh: Arc<dyn GhApi>) -> Arc<dyn ConditionalRead> {
        Arc::new(GhCliConditionalRead::new(gh))
    }
}

fn transport_error(message: impl Into<String>) -> GithubReadError {
    GithubReadError {
        status: None,
        message: message.into(),
        retry_after_s: None,
        rate_limit: None,
    }
}

/// What every answer's headers carry, whatever its status.
#[derive(Default)]
struct AnswerHeaders {
    etag: Option<String>,
    poll_interval_ms: Option<u64>,
    rate_limit: Option<RateLimit>,
    retry_after_s: Option<u64>,
}

impl AnswerHeaders {
    /// `header` looks a header up by lowercase name.
    fn read(header: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str| header(name).and_then(|v| v.trim().parse::<u64>().ok());
        let rate_limit = match (number("x-ratelimit-remaining"), number("x-ratelimit-reset")) {
            (Some(remaining), Some(reset_at_unix_s)) => Some(RateLimit {
                remaining: u32::try_from(remaining).unwrap_or(u32::MAX),
                reset_at_unix_s,
            }),
            _ => None,
        };
        Self {
            etag: header("etag"),
            poll_interval_ms: header("x-poll-interval").and_then(|v| seconds_to_ms(&v)),
            rate_limit,
            retry_after_s: number("retry-after"),
        }
    }

    /// The answer for `status`: `304`, a `2xx` with `body`, or a [`GithubReadError`].
    fn into_answer(
        self,
        status: u16,
        body: impl FnOnce() -> String,
        failure: impl FnOnce() -> String,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        match status {
            304 => Ok(ConditionalAnswer::NotModified {
                poll_interval_ms: self.poll_interval_ms,
                rate_limit: self.rate_limit,
            }),
            200..=299 => Ok(ConditionalAnswer::Modified {
                body: body(),
                etag: self.etag,
                poll_interval_ms: self.poll_interval_ms,
                rate_limit: self.rate_limit,
            }),
            other => Err(GithubReadError {
                status: Some(other),
                message: failure(),
                retry_after_s: self.retry_after_s,
                rate_limit: self.rate_limit,
            }),
        }
    }
}

fn seconds_to_ms(seconds: &str) -> Option<u64> {
    seconds.trim().parse::<u64>().ok().map(|s| s * 1000)
}

fn split_head_body(raw: &str) -> (&str, &str) {
    match (raw.find("\r\n\r\n"), raw.find("\n\n")) {
        (Some(i), _) => (&raw[..i], &raw[i + 4..]),
        (None, Some(i)) => (&raw[..i], &raw[i + 2..]),
        (None, None) => (raw, ""),
    }
}

/// [`ConditionalRead`] over REST with a token resolved on every read.
pub struct RestConditionalRead {
    api_base: String,
    token: TokenSource,
    client: reqwest::Client,
}

impl RestConditionalRead {
    pub fn new(api_base: impl Into<String>, token: TokenSource) -> Self {
        Self {
            api_base: api_base.into(),
            token,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl ConditionalRead for RestConditionalRead {
    async fn get(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        let token = (self.token)().map_err(|e| transport_error(e.to_string()))?;
        let mut request = self
            .client
            .get(format!("{}/{path}", self.api_base.trim_end_matches('/')))
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "tddy-github-inbox")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = if_none_match {
            request = request.header("If-None-Match", etag);
        }
        let response = request
            .send()
            .await
            .map_err(|e| transport_error(e.to_string()))?;
        let status = response.status().as_u16();
        let headers = AnswerHeaders::read(|name| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        });
        let body = if status == 304 {
            String::new()
        } else {
            response
                .text()
                .await
                .map_err(|e| transport_error(e.to_string()))?
        };
        headers.into_answer(
            status,
            || body.clone(),
            || format!("GitHub answered HTTP {status} for {path}: {body}"),
        )
    }
}

/// [`ConditionalRead`] over the host's `gh` login (`gh api -i`).
pub struct GhCliConditionalRead {
    gh: Arc<dyn GhApi>,
}

impl GhCliConditionalRead {
    pub fn new(gh: Arc<dyn GhApi>) -> Self {
        Self { gh }
    }
}

#[async_trait]
impl ConditionalRead for GhCliConditionalRead {
    async fn get(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<ConditionalAnswer, GithubReadError> {
        let out = self
            .gh
            .api_with_headers(path, if_none_match)
            .await
            .map_err(|e| transport_error(e.to_string()))?;
        let (head, body) = split_head_body(&out.stdout);
        let mut lines = head.lines();
        // `gh` exits non-zero for any non-2xx, a 304 included: the status line decides.
        let status: u16 = lines
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse().ok())
            .ok_or_else(|| {
                transport_error(format!(
                    "gh printed no HTTP status line for {path} (exit {})",
                    out.exit_code
                ))
            })?;
        let headers = AnswerHeaders::read(|name| {
            head.lines().skip(1).find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.trim()
                    .eq_ignore_ascii_case(name)
                    .then(|| value.trim().to_string())
            })
        });
        headers.into_answer(
            status,
            || body.to_string(),
            || {
                format!(
                    "gh answered HTTP {status} for {path} (exit {}): {body}",
                    out.exit_code
                )
            },
        )
    }
}
