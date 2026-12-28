//! GitHub pull-request helpers and MCP registration surface for agents (GitHub REST).
//!
//! Moved here from `tddy-workflow-recipes` (which re-exported it from `tddy-github`): the MCP
//! server of this crate is the module's only user.

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::{json, Value};

use tddy_github_api::api::github_rest_common::{
    GITHUB_ACCEPT, GITHUB_API_VERSION, USER_AGENT_TDDY_TOOLS,
};

/// Stable MCP tool names for GitHub PR operations (must match MCP registration).
pub const GITHUB_CREATE_PULL_REQUEST_MCP_NAME: &str = "github_create_pull_request";
pub const GITHUB_UPDATE_PULL_REQUEST_MCP_NAME: &str = "github_update_pull_request";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedHttpRequest {
    pub method: String,
    pub path: String,
    /// Captured HTTP headers (e.g. `Authorization`, `Accept`, `User-Agent`) for tests and debugging.
    pub headers: BTreeMap<String, String>,
    pub body: serde_json::Value,
}

/// Test-only transport that records GitHub REST calls without network I/O.
#[derive(Debug, Default)]
pub struct MockGithubTransport {
    pub requests: Vec<RecordedHttpRequest>,
}

impl MockGithubTransport {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone)]
pub struct CreatePullRequestParams {
    pub owner: String,
    pub repo: String,
    pub title: String,
    pub head: String,
    pub base: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct UpdatePullRequestParams {
    pub owner: String,
    pub repo: String,
    pub pull_number: u64,
    pub title: Option<String>,
    pub body: Option<String>,
    pub draft: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GithubPrError {
    /// No token was supplied, or it was blank.
    AuthenticationRequired,
    /// Transport, HTTP, or API error (message must never include token material).
    Rest(String),
}

impl std::fmt::Display for GithubPrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GithubPrError::AuthenticationRequired => {
                write!(
                    f,
                    "GitHub authentication required: no GitHub account is resolved for this operation"
                )
            }
            GithubPrError::Rest(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for GithubPrError {}

/// Headers for GitHub REST calls (Bearer, Accept, User-Agent, API version).
#[must_use]
pub fn github_rest_headers(token: &str) -> BTreeMap<String, String> {
    let mut h = BTreeMap::new();
    h.insert("Authorization".into(), format!("Bearer {}", token.trim()));
    h.insert("Accept".into(), GITHUB_ACCEPT.into());
    h.insert("User-Agent".into(), USER_AGENT_TDDY_TOOLS.into());
    h.insert("X-GitHub-Api-Version".into(), GITHUB_API_VERSION.into());
    h
}

fn build_create_pull_request_json(params: &CreatePullRequestParams) -> Value {
    json!({
        "title": params.title,
        "head": params.head,
        "base": params.base,
        "body": params.body,
    })
}

fn build_update_pull_request_json(params: &UpdatePullRequestParams) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(ref t) = params.title {
        m.insert("title".into(), json!(t));
    }
    if let Some(ref b) = params.body {
        m.insert("body".into(), json!(b));
    }
    if let Some(d) = params.draft {
        m.insert("draft".into(), json!(d));
    }
    Value::Object(m)
}

/// Names of GitHub PR MCP tools exposed by `tddy-tools --mcp`.
pub fn registered_github_pr_mcp_tool_names() -> Vec<&'static str> {
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "registered_github_pr_mcp_tool_names: {} + {}",
        GITHUB_CREATE_PULL_REQUEST_MCP_NAME,
        GITHUB_UPDATE_PULL_REQUEST_MCP_NAME
    );
    vec![
        GITHUB_CREATE_PULL_REQUEST_MCP_NAME,
        GITHUB_UPDATE_PULL_REQUEST_MCP_NAME,
    ]
}

/// Create a pull request via the GitHub REST API (recorded on `MockGithubTransport` in tests).
pub fn create_pull_request(
    transport: &mut MockGithubTransport,
    params: &CreatePullRequestParams,
    token: &str,
) -> Result<u64, GithubPrError> {
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "create_pull_request (mock transport) owner={} repo={}",
        params.owner,
        params.repo
    );
    if token.trim().is_empty() {
        log::info!(
            target: "tddy_workflow_recipes::github_pr",
            "create_pull_request: no token supplied — rejecting before HTTP"
        );
        return Err(GithubPrError::AuthenticationRequired);
    }

    let headers = github_rest_headers(token);
    let body = build_create_pull_request_json(params);
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "create_pull_request: recording POST /repos/{}/{}/pulls header_keys={:?}",
        params.owner,
        params.repo,
        headers.keys().collect::<Vec<_>>()
    );

    transport.requests.push(RecordedHttpRequest {
        method: "POST".into(),
        path: format!("/repos/{}/{}/pulls", params.owner, params.repo),
        headers,
        body,
    });
    Ok(1)
}

/// Update an existing pull request (metadata).
pub fn update_pull_request(
    transport: &mut MockGithubTransport,
    params: &UpdatePullRequestParams,
    token: &str,
) -> Result<(), GithubPrError> {
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "update_pull_request (mock transport) owner={} repo={} pr={}",
        params.owner,
        params.repo,
        params.pull_number
    );
    if token.trim().is_empty() {
        log::info!(
            target: "tddy_workflow_recipes::github_pr",
            "update_pull_request: no token supplied — rejecting before HTTP"
        );
        return Err(GithubPrError::AuthenticationRequired);
    }

    let headers = github_rest_headers(token);
    let body = build_update_pull_request_json(params);
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "update_pull_request: recording PATCH pulls/{} header_keys={:?}",
        params.pull_number,
        headers.keys().collect::<Vec<_>>()
    );

    transport.requests.push(RecordedHttpRequest {
        method: "PATCH".into(),
        path: format!(
            "/repos/{}/{}/pulls/{}",
            params.owner, params.repo, params.pull_number
        ),
        headers,
        body,
    });
    Ok(())
}

/// Create a pull request over the network (used by MCP). Requires `curl` on `PATH`.
pub fn create_pull_request_via_rest_api(
    fs: &dyn tddy_fs_contract::Fs,
    params: &CreatePullRequestParams,
    token: &str,
) -> Result<u64, GithubPrError> {
    log::info!(
        target: "tddy_workflow_recipes::github_pr",
        "create_pull_request_via_rest_api owner={} repo={}",
        params.owner,
        params.repo
    );
    if token.trim().is_empty() {
        return Err(GithubPrError::AuthenticationRequired);
    }
    let url = format!(
        "https://api.github.com/repos/{}/{}/pulls",
        params.owner, params.repo
    );
    let body = build_create_pull_request_json(params);
    let (status, raw) = curl_github_json(fs, "POST", &url, &body, token)?;
    if !(200..300).contains(&status) {
        log::debug!(
            target: "tddy_workflow_recipes::github_pr",
            "create_pull_request_via_rest_api: HTTP {} body_len={}",
            status,
            raw.len()
        );
        return Err(GithubPrError::Rest(format!(
            "GitHub API create pull request failed with HTTP {status}"
        )));
    }
    let v: Value = serde_json::from_slice(&raw).map_err(|e| {
        GithubPrError::Rest(format!(
            "failed to parse GitHub create pull response JSON: {e}"
        ))
    })?;
    let number = v
        .get("number")
        .and_then(|n| n.as_u64())
        .ok_or_else(|| GithubPrError::Rest("GitHub create pull response missing number".into()))?;
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "create_pull_request_via_rest_api: created pull #{}",
        number
    );
    Ok(number)
}

/// Update a pull request over the network (used by MCP). Requires `curl` on `PATH`.
pub fn update_pull_request_via_rest_api(
    fs: &dyn tddy_fs_contract::Fs,
    params: &UpdatePullRequestParams,
    token: &str,
) -> Result<(), GithubPrError> {
    log::info!(
        target: "tddy_workflow_recipes::github_pr",
        "update_pull_request_via_rest_api owner={} repo={} pr={}",
        params.owner,
        params.repo,
        params.pull_number
    );
    if token.trim().is_empty() {
        return Err(GithubPrError::AuthenticationRequired);
    }
    let url = format!(
        "https://api.github.com/repos/{}/{}/pulls/{}",
        params.owner, params.repo, params.pull_number
    );
    let body = build_update_pull_request_json(params);
    let (status, raw) = curl_github_json(fs, "PATCH", &url, &body, token)?;
    if !(200..300).contains(&status) {
        log::debug!(
            target: "tddy_workflow_recipes::github_pr",
            "update_pull_request_via_rest_api: HTTP {} body_len={}",
            status,
            raw.len()
        );
        return Err(GithubPrError::Rest(format!(
            "GitHub API update pull request failed with HTTP {status}"
        )));
    }
    log::debug!(
        target: "tddy_workflow_recipes::github_pr",
        "update_pull_request_via_rest_api: success pr={}",
        params.pull_number
    );
    let _ = raw;
    Ok(())
}

fn curl_github_json(
    fs: &dyn tddy_fs_contract::Fs,
    method: &str,
    url: &str,
    json_body: &Value,
    token: &str,
) -> Result<(u16, Vec<u8>), GithubPrError> {
    let dir = tempfile::tempdir().map_err(|e| GithubPrError::Rest(e.to_string()))?;
    let body_path = dir.path().join("body.json");
    let out_path = dir.path().join("out.json");
    fs.write(
        &body_path,
        &serde_json::to_vec(json_body).map_err(|e| GithubPrError::Rest(e.to_string()))?,
    )
    .map_err(|e| GithubPrError::Rest(e.to_string()))?;

    let output = Command::new("curl")
        .arg("-sS")
        .arg("-L")
        .arg("-o")
        .arg(&out_path)
        .arg("-w")
        .arg("%{http_code}")
        .arg("-X")
        .arg(method)
        .arg("-H")
        .arg(format!("Authorization: Bearer {}", token.trim()))
        .arg("-H")
        .arg(format!("Accept: {GITHUB_ACCEPT}"))
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("-H")
        .arg(format!("User-Agent: {USER_AGENT_TDDY_TOOLS}"))
        .arg("-H")
        .arg(format!("X-GitHub-Api-Version: {GITHUB_API_VERSION}"))
        .arg("--data-binary")
        .arg(format!("@{}", body_path.display()))
        .arg(url)
        .output()
        .map_err(|e| GithubPrError::Rest(format!("curl ({method} {url}): {e}")))?;

    if !output.status.success() {
        return Err(GithubPrError::Rest(format!(
            "curl failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }

    let code_str = String::from_utf8_lossy(&output.stdout);
    let status: u16 = code_str.trim().parse().map_err(|e| {
        GithubPrError::Rest(format!(
            "curl: invalid HTTP status {:?}: {e}",
            code_str.trim()
        ))
    })?;

    let bytes = fs
        .read(&out_path)
        .map_err(|e| GithubPrError::Rest(e.to_string()))?;
    Ok((status, bytes))
}

#[cfg(test)]
mod red_unit_tests {
    use super::*;
    use serde_json::json;

    fn a_pull_request(head: &str, base: &str, body: &str) -> CreatePullRequestParams {
        CreatePullRequestParams {
            owner: "o".into(),
            repo: "r".into(),
            title: "t".into(),
            head: head.into(),
            base: base.into(),
            body: body.into(),
        }
    }

    #[test]
    fn github_rest_recorded_request_includes_bearer_and_accept_headers() {
        // Given
        let mut transport = MockGithubTransport::new();
        let params = a_pull_request("h", "main", "b");

        // When
        create_pull_request(&mut transport, &params, "ghp_unit_test_token")
            .expect("authenticated create");

        // Then
        let req = transport.requests.first().expect("one request");
        assert_eq!(
            req.headers.get("Authorization").map(String::as_str),
            Some("Bearer ghp_unit_test_token"),
            "the supplied token is the one the request carries; headers={:?}",
            req.headers
        );
        assert_eq!(
            req.headers.get("Accept").map(String::as_str),
            Some("application/vnd.github+json")
        );
    }

    #[test]
    fn registered_github_pr_mcp_tool_names_includes_create_and_update() {
        // When / Then
        let names = registered_github_pr_mcp_tool_names();
        assert_eq!(
            names,
            vec![
                GITHUB_CREATE_PULL_REQUEST_MCP_NAME,
                GITHUB_UPDATE_PULL_REQUEST_MCP_NAME
            ]
        );
    }

    #[test]
    fn create_pull_request_rejects_without_a_token() {
        // Given no credential
        let mut transport = MockGithubTransport::new();
        let params = a_pull_request("h", "b", "x");

        // When
        let result = create_pull_request(&mut transport, &params, "");

        // Then it is refused and nothing is recorded
        assert!(matches!(result, Err(GithubPrError::AuthenticationRequired)));
        assert!(transport.requests.is_empty());
    }

    #[test]
    fn update_pull_request_rejects_a_blank_token() {
        // Given a blank credential
        let mut transport = MockGithubTransport::new();
        let params = UpdatePullRequestParams {
            owner: "o".into(),
            repo: "r".into(),
            pull_number: 1,
            title: None,
            body: None,
            draft: None,
        };

        // When
        let result = update_pull_request(&mut transport, &params, "   ");

        // Then it is refused and nothing is recorded
        assert!(matches!(result, Err(GithubPrError::AuthenticationRequired)));
        assert!(transport.requests.is_empty());
    }

    #[test]
    fn create_pull_request_json_body_matches_github_pulls_contract() {
        // Given
        let mut transport = MockGithubTransport::new();
        let params = a_pull_request("feat", "main", "BB");

        // When
        create_pull_request(&mut transport, &params, "ghp_unit").unwrap();

        // Then
        assert_eq!(
            transport.requests[0].body,
            json!({
                "title": "t",
                "head": "feat",
                "base": "main",
                "body": "BB"
            })
        );
    }
}
