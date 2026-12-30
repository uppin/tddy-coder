//! The registered-stack values and parsers live in the crate's interface
//! ([`tddy_github_api::api::stacks`]); this path is kept so existing callers keep working. The
//! client that reads the answers — over the same curl transport as the PR API — is the
//! implementation.

pub use tddy_github_api::api::stacks::{
    parse_stack, parse_stack_list, GithubStack, GithubStackApi, StackPull,
};
use tddy_session_store_api::api::error::WorkflowError;

use crate::github_rest_common;
use crate::pr_api::RealGithubPrApi;

impl GithubStackApi for RealGithubPrApi {
    fn get_stack(&self, number: u64) -> Result<GithubStack, WorkflowError> {
        let token = self.require_token("RealGithubPrApi::get_stack")?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("stacks/{number}"),
            &[],
            &token,
        )?;
        parse_stack(&body).map_err(|e| {
            WorkflowError::WriteFailed(format!("get_stack: reading stack #{number}: {e}"))
        })
    }

    fn stack_of_pr(&self, pull_number: u64) -> Result<Option<GithubStack>, WorkflowError> {
        let token = self.require_token("RealGithubPrApi::stack_of_pr")?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            "stacks",
            &[("pull_request", &pull_number.to_string())],
            &token,
        )?;
        let stacks = parse_stack_list(&body).map_err(|e| {
            WorkflowError::WriteFailed(format!(
                "stack_of_pr: listing the stacks of PR #{pull_number}: {e}"
            ))
        })?;
        Ok(stacks.into_iter().next())
    }
}
