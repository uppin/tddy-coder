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
    let _ = body;
    // TODO(group-model): implement
    unimplemented!("parse_stack")
}

/// Parse a stack listing (`GET …/stacks?pull_request={n}`): the stacks it holds, in order.
pub fn parse_stack_list(body: &str) -> Result<Vec<GithubStack>, String> {
    let _ = body;
    // TODO(group-model): implement
    unimplemented!("parse_stack_list")
}

impl GithubStackApi for crate::pr_api::RealGithubPrApi {
    fn get_stack(&self, number: u64) -> Result<GithubStack, tddy_core::WorkflowError> {
        let _ = number;
        // TODO(group-model): implement — `curl_github_get_json_with_token(.., "stacks/{n}", ..)`
        // then `parse_stack`.
        unimplemented!("RealGithubPrApi::get_stack")
    }

    fn stack_of_pr(
        &self,
        pull_number: u64,
    ) -> Result<Option<GithubStack>, tddy_core::WorkflowError> {
        let _ = pull_number;
        // TODO(group-model): implement — `stacks?pull_request={n}` then `parse_stack_list`.
        unimplemented!("RealGithubPrApi::stack_of_pr")
    }
}
