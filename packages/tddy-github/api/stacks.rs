//! GitHub's registered PR stacks (`#pr-groups` 1/5): the stack `gh stack link` registers, read
//! through the REST API (`GET repos/{o}/{r}/stacks/{n}`, `GET repos/{o}/{r}/stacks?pull_request={n}`),
//! with the pure parsers of the answers. The client that fetches the answers stays in `tddy-github`.
//!
//! Distinct from the host's *local* `gh stack` tracking (`tddy-github`'s `gh_stack` module): a
//! stack registered on GitHub is readable from any host, by number or by a member PR.

use tddy_session_store_api::api::error::WorkflowError;

/// One registered stack, its pull requests bottom first (as GitHub lists them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubStack {
    pub number: u64,
    /// The branch the stack's bottom PR targets (e.g. `master`).
    pub base_ref: String,
    /// GitHub's `open` flag: false once every member has merged or the stack was closed.
    pub open: bool,
    pub pulls: Vec<StackPull>,
}

/// One pull request of a stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackPull {
    pub number: u64,
    pub head_branch: String,
    pub head_sha: String,
    pub url: String,
}

/// Reading registered stacks of one repository.
pub trait GithubStackApi: Send + Sync {
    /// Stack `number`. A stack that does not exist (never registered, or unstacked) is an error
    /// naming it.
    fn get_stack(&self, number: u64) -> Result<GithubStack, WorkflowError>;

    /// The stack `pull_number` belongs to, or `None` when it is in no registered stack.
    fn stack_of_pr(&self, pull_number: u64) -> Result<Option<GithubStack>, WorkflowError>;
}

/// Parse one stack (`GET …/stacks/{n}`).
pub fn parse_stack(body: &str) -> Result<GithubStack, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("parse_stack: JSON parse error: {e}"))?;
    stack_of(&value)
}

/// The stack `value` describes, its pulls bottom first.
fn stack_of(value: &serde_json::Value) -> Result<GithubStack, String> {
    let refused = |what: &str| format!("parse_stack: {what}");
    let number = value
        .get("number")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| refused("a stack response names no `number`"))?;
    let open = value
        .get("open")
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| refused("a stack response names no `open`"))?;
    let base_ref = value
        .pointer("/base/ref")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| refused("a stack response names no `base.ref`"))?
        .to_string();
    let pulls_json = value
        .get("pull_requests")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| refused("a stack response names no `pull_requests` array"))?;
    let pulls = pulls_json
        .iter()
        .map(|pull| {
            let number = pull
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| refused("a stack pull names no `number`"))?;
            let head_branch = pull
                .pointer("/head/ref")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| refused("a stack pull names no `head.ref`"))?
                .to_string();
            let head_sha = pull
                .pointer("/head/sha")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| refused("a stack pull names no `head.sha`"))?
                .to_string();
            let url = pull
                .get("html_url")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| refused("a stack pull names no `html_url`"))?
                .to_string();
            Ok(StackPull {
                number,
                head_branch,
                head_sha,
                url,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(GithubStack {
        number,
        base_ref,
        open,
        pulls,
    })
}

/// Parse a stack listing (`GET …/stacks?pull_request={n}`): the stacks it holds, in order.
pub fn parse_stack_list(body: &str) -> Result<Vec<GithubStack>, String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("parse_stack_list: JSON parse error: {e}"))?;
    let stacks = value
        .as_array()
        .ok_or_else(|| format!("parse_stack_list: expected an array, got: {value}"))?;
    stacks.iter().map(stack_of).collect()
}
