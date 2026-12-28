//! What a caller of the GitHub surface needs without the REST client, the `gh` calls or the auth
//! service: the pull-request values and traits, the registered-stack values, the conditional-read
//! values and trait, the trunk-feed values and traits, the OAuth provider and the device-login
//! types, the login-admission seam, the REST constants, and the pure parsers that build those
//! values from GitHub's answers.
//!
//! The REST client (the `curl` transport), the conditional-read transports, the `gh` calls, the
//! stub and real providers and the auth service stay in the implementation; `tddy-github`
//! re-exports this interface at `tddy_github::api` and at every old module path.

pub mod auth_service;
pub mod check_runs;
pub mod conditional;
pub mod github_rest_common;
pub mod pr_api;
pub mod pr_json;
pub mod provider;
pub mod stacks;
pub mod trunk_feed;
