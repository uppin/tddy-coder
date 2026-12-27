//! GitHub's registered PR stacks (`#pr-groups` 1/5): the stack `gh stack link` registers, read
//! through the REST API (`GET repos/{o}/{r}/stacks/{n}`, `GET repos/{o}/{r}/stacks?pull_request={n}`).
//!
//! Distinct from [`crate::gh_stack`], which reads the host's *local* `gh stack` tracking: a stack
//! registered on GitHub is readable from any host, by number or by a member PR.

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
    fn get_stack(&self, number: u64) -> Result<GithubStack, tddy_core::WorkflowError>;

    /// The stack `pull_number` belongs to, or `None` when it is in no registered stack.
    fn stack_of_pr(
        &self,
        pull_number: u64,
    ) -> Result<Option<GithubStack>, tddy_core::WorkflowError>;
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

impl GithubStackApi for crate::pr_api::RealGithubPrApi {
    fn get_stack(&self, number: u64) -> Result<GithubStack, tddy_core::WorkflowError> {
        let token = self.require_token("RealGithubPrApi::get_stack")?;
        let body = crate::github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("stacks/{number}"),
            &[],
            &token,
        )?;
        parse_stack(&body).map_err(|e| {
            tddy_core::WorkflowError::WriteFailed(format!(
                "get_stack: reading stack #{number}: {e}"
            ))
        })
    }

    fn stack_of_pr(
        &self,
        pull_number: u64,
    ) -> Result<Option<GithubStack>, tddy_core::WorkflowError> {
        let token = self.require_token("RealGithubPrApi::stack_of_pr")?;
        let body = crate::github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            "stacks",
            &[("pull_request", &pull_number.to_string())],
            &token,
        )?;
        let stacks = parse_stack_list(&body).map_err(|e| {
            tddy_core::WorkflowError::WriteFailed(format!(
                "stack_of_pr: listing the stacks of PR #{pull_number}: {e}"
            ))
        })?;
        Ok(stacks.into_iter().next())
    }
}
