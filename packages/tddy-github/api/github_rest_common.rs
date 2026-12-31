//! The GitHub REST constants every caller of the API names — the hosts, the headers and the
//! user agents. The curl transport that sends them stays in `tddy-github`.
//!
//! Keep `Accept` and `X-GitHub-Api-Version` in sync across merge-pr curl and tddy-tools GitHub PR helpers.

/// GitHub REST API version header value (REST API v2022-11-28).
pub const GITHUB_API_VERSION: &str = "2022-11-28";

/// Required `Accept` header for GitHub REST JSON responses.
pub const GITHUB_ACCEPT: &str = "application/vnd.github+json";

/// `User-Agent` for merge-pr workflow curl calls (historical identifier).
pub const USER_AGENT_MERGE_PR: &str = "tddy-coder-workflow-recipes";

/// `User-Agent` for **tddy-tools** GitHub PR MCP / REST calls.
pub const USER_AGENT_TDDY_TOOLS: &str = "tddy-tools";

/// Root of the GitHub REST API. Every call is built from a base the caller names — this one in
/// production, a local listener where a test stands in for GitHub — never from the environment.
pub const GITHUB_API_BASE: &str = "https://api.github.com";

/// How a REST failure caused by a refused token is worded.
pub const REJECTED_CREDENTIAL_ANSWER: &str = "returned HTTP 401";
