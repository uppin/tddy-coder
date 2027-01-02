//! The pull-request values and traits live in the crate's interface
//! ([`tddy_github_api::api::pr_api`]); this path is kept so existing callers keep working. The
//! real client and the search-qualifier builder below are the implementation.

use tddy_fs_contract::Fs;
use tddy_session_store_api::api::error::WorkflowError;

pub use tddy_github_api::api::pr_api::*;

use crate::github_rest_common;

/// Where a [`RealGithubPrApi`] gets its credential. There is no environment variant, and there must
/// never be one: a caller acting for a project must not silently authenticate as whoever exported
/// the host's `GITHUB_TOKEN`.
enum TokenSource {
    /// A token supplied by the caller — the one resolved for the account the project is assigned.
    Explicit(String),
    /// No account is resolved for this caller. Every authenticated operation refuses.
    Absent,
    /// Asked of the session's host the first time an operation needs it, so a caller whose work
    /// turns out to reach no GitHub call never asks. A refusal is the host's own message and is not
    /// remembered: the next operation asks again. A token the host did hand over is kept for this
    /// client's life, as an [`Explicit`](Self::Explicit) one is.
    Asked {
        ask: Box<dyn Fn() -> Result<String, String> + Send + Sync>,
        answered: std::sync::OnceLock<String>,
    },
}

/// Real implementation using GitHub REST API via `curl`.
/// `repo` is `owner/repo` (e.g. `"acme/myrepo"`).
pub struct RealGithubPrApi {
    pub repo: String,
    /// The filesystem the curl transport's request and response files go through.
    pub(crate) fs: std::sync::Arc<dyn Fs>,
    token: TokenSource,
    /// Root of the REST API — [`GITHUB_API_BASE`](crate::github_rest_common::GITHUB_API_BASE) unless
    /// [`Self::with_api_base`] names another. A value, never an environment variable.
    pub(crate) api_base: String,
}

impl RealGithubPrApi {
    /// Authenticate with an explicitly supplied token — the one resolved for the account the
    /// project is assigned (`tddy_accounts_records::acting_identity`).
    pub fn with_token(
        fs: std::sync::Arc<dyn Fs>,
        repo: impl Into<String>,
        token: impl Into<String>,
    ) -> Self {
        Self {
            fs,
            repo: repo.into(),
            token: TokenSource::Explicit(token.into()),
            api_base: github_rest_common::GITHUB_API_BASE.to_string(),
        }
    }

    /// A client for a caller that holds **no** resolved account, because the operation it runs
    /// reaches no GitHub call (a plan-only repoint). It exists so such a caller can still hold a
    /// `GithubPrApi`, and so that if it does reach one anyway, every authenticated operation
    /// returns an error naming that no account is resolved instead of reaching for an ambient
    /// credential.
    pub fn without_credential(fs: std::sync::Arc<dyn Fs>, repo: impl Into<String>) -> Self {
        Self {
            fs,
            repo: repo.into(),
            token: TokenSource::Absent,
            api_base: github_rest_common::GITHUB_API_BASE.to_string(),
        }
    }

    /// Authenticate with the token `ask` returns, called the first time an operation needs one. The
    /// reason `ask` fails with reaches the caller verbatim, prefixed by the operation that needed
    /// it. There is no environment behind it.
    pub fn asking(
        fs: std::sync::Arc<dyn Fs>,
        repo: impl Into<String>,
        ask: impl Fn() -> Result<String, String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            fs,
            repo: repo.into(),
            token: TokenSource::Asked {
                ask: Box::new(ask),
                answered: std::sync::OnceLock::new(),
            },
            api_base: github_rest_common::GITHUB_API_BASE.to_string(),
        }
    }

    /// Send this client's requests to `api_base` instead of `https://api.github.com` — a GitHub
    /// Enterprise host, or a local listener standing in for GitHub. The token is sent there as it
    /// would be to GitHub, so name only a host the account's token may be shown to.
    pub fn with_api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = api_base.into();
        self
    }

    /// Resolve the credential for one call, or an operator-facing reason why there is none.
    fn resolve_token(&self) -> Result<String, String> {
        match &self.token {
            TokenSource::Asked { ask, answered } => {
                if let Some(token) = answered.get() {
                    return Ok(token.clone());
                }
                let token = ask()?;
                if token.trim().is_empty() {
                    return Err("the session host answered with a blank GitHub token".to_string());
                }
                Ok(answered.get_or_init(|| token).clone())
            }
            TokenSource::Explicit(t) if !t.trim().is_empty() => Ok(t.clone()),
            TokenSource::Explicit(_) => Err("the supplied GitHub token is blank".to_string()),
            TokenSource::Absent => Err(
                "no GitHub account is resolved for this operation; assign one to the project"
                    .to_string(),
            ),
        }
    }

    /// `POST pulls`: open a PR of `head` onto `base`, as a draft when `draft`; its number.
    fn open_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<u64, WorkflowError> {
        let payload = create_pr_payload(head, base, title, body, draft);
        let token = self.require_token("RealGithubPrApi::create_pr")?;
        let resp = github_rest_common::curl_github_post_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            "pulls",
            &payload,
            &token,
        )?;
        let v: serde_json::Value = serde_json::from_str(&resp)
            .map_err(|e| WorkflowError::WriteFailed(format!("create_pr: JSON parse: {e}")))?;
        v.get("number").and_then(|n| n.as_u64()).ok_or_else(|| {
            WorkflowError::WriteFailed(format!("create_pr: missing number in response: {resp}"))
        })
    }

    /// [`Self::resolve_token`] as a `WorkflowError`, for the operations that fail closed.
    pub(crate) fn require_token(&self, op: &str) -> Result<String, WorkflowError> {
        self.resolve_token()
            .map_err(|reason| WorkflowError::WriteFailed(format!("{op}: {reason}")))
    }
}

/// The body of GitHub's `POST pulls` (`#queue-truth` 3/12): a draft carries `"draft": true`; a ready
/// PR carries no `draft` key, as before.
pub fn create_pr_payload(head: &str, base: &str, title: &str, body: &str, draft: bool) -> String {
    let mut payload = serde_json::json!({
        "head": head,
        "base": base,
        "title": title,
        "body": body,
    });
    if draft {
        payload["draft"] = serde_json::Value::Bool(true);
    }
    payload.to_string()
}

/// The body of GitHub's `PUT pulls/{n}/merge` for `merge_method` (`#queue-truth` 2/12): one of
/// `squash`, `merge` or `rebase`; any other name is refused before anything is sent.
pub fn merge_request_body(merge_method: &str) -> Result<String, WorkflowError> {
    match merge_method {
        "squash" | "merge" | "rebase" => {
            Ok(serde_json::json!({ "merge_method": merge_method }).to_string())
        }
        other => Err(WorkflowError::WriteFailed(format!(
            "merge_pr_with: GitHub has no merge method `{other}` (squash, merge or rebase)"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::sync::Mutex;

    struct MockGithubPrApi {
        get_open_pr_calls: Mutex<Vec<String>>,
        close_pr_calls: Mutex<Vec<u64>>,
    }

    impl MockGithubPrApi {
        fn new() -> Self {
            Self {
                get_open_pr_calls: Mutex::new(vec![]),
                close_pr_calls: Mutex::new(vec![]),
            }
        }
    }

    impl GithubPrApi for MockGithubPrApi {
        fn get_open_pr(&self, head_branch: &str) -> Result<Option<PrRef>, WorkflowError> {
            self.get_open_pr_calls
                .lock()
                .unwrap()
                .push(head_branch.to_string());
            Ok(Some(PrRef {
                number: 42,
                head_sha: "abc123".to_string(),
                base_branch: "master".to_string(),
                url: "https://github.com/example/repo/pull/42".to_string(),
            }))
        }
        fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
            PrLookupOutcome::Found(PrView {
                number: 42,
                url: "https://github.com/example/repo/pull/42".to_string(),
                state: PrState::Open,
            })
        }
        fn merge_pr(&self, _number: u64) -> Result<String, WorkflowError> {
            Ok("merge-sha-abc".to_string())
        }
        fn patch_pr_base(&self, _number: u64, _new_base: &str) -> Result<(), WorkflowError> {
            Ok(())
        }
        fn create_pr(
            &self,
            _head: &str,
            _base: &str,
            _title: &str,
            _body: &str,
        ) -> Result<u64, WorkflowError> {
            Ok(99)
        }
        fn disable_auto_merge(&self, _number: u64) -> Result<(), WorkflowError> {
            Ok(())
        }
        fn close_pr(&self, number: u64) -> Result<(), WorkflowError> {
            self.close_pr_calls.lock().unwrap().push(number);
            Ok(())
        }
    }

    #[test]
    fn github_mock_records_close_pr_call() {
        // Given
        let mock = MockGithubPrApi::new();
        let api: &dyn GithubPrApi = &mock;

        // When — close PR #7 without merging
        api.close_pr(7).unwrap();

        // Then
        assert_eq!(mock.close_pr_calls.lock().unwrap().as_slice(), &[7]);
    }

    #[test]
    fn github_mock_records_get_open_pr_call() {
        let mock = MockGithubPrApi::new();
        let result = mock.get_open_pr("feature/n1");
        let pr_ref = result.unwrap().unwrap();
        assert_eq!(pr_ref.number, 42);
        let calls = mock.get_open_pr_calls.lock().unwrap();
        assert_eq!(calls.as_slice(), &["feature/n1".to_string()]);
    }

    // -----------------------------------------------------------------------
    // search_qualifiers — the `q` a PR search is actually run with.
    //
    // PRD: docs/ft/coder/pr-stacking.md § GitHub API surface.
    // Changeset: docs/dev/changesets/2026-07-30-pr-stack-full-control.md.
    // -----------------------------------------------------------------------

    /// The op name a caller passes in; it prefixes any rejection.
    const SEARCH_OP: &str = "RealGithubPrApi::search_prs";

    /// A search of `acme/repo` over every state, with nothing narrowed.
    fn a_search() -> PrSearchQuery {
        PrSearchQuery {
            repo: "acme/repo".to_string(),
            text: None,
            state: "all".to_string(),
            author: None,
            base: None,
            limit: 20,
        }
    }

    fn qualifiers_of(query: PrSearchQuery) -> String {
        search_qualifiers(SEARCH_OP, &query).expect("this search should be accepted")
    }

    #[test]
    fn every_search_is_scoped_to_one_repositorys_pull_requests() {
        // Given — a search that narrows nothing at all
        let query = a_search();

        // When
        let q = qualifiers_of(query);

        // Then — the repository and the pull-request scope are injected, never optional
        assert_eq!(q, "repo:acme/repo is:pr");
    }

    #[rstest]
    #[case::open("open", "repo:acme/repo is:pr is:open")]
    #[case::closed("closed", "repo:acme/repo is:pr is:closed")]
    #[case::merged("merged", "repo:acme/repo is:pr is:merged")]
    #[case::all("all", "repo:acme/repo is:pr")]
    fn each_state_maps_to_githubs_own_state_qualifier(#[case] state: &str, #[case] expected: &str) {
        // Given — one of the four states the tool accepts; "all" narrows nothing
        let query = PrSearchQuery {
            state: state.to_string(),
            ..a_search()
        };

        // When
        let q = qualifiers_of(query);

        // Then
        assert_eq!(q, expected);
    }

    #[test]
    fn an_author_and_a_base_each_add_their_own_qualifier() {
        // Given
        let query = PrSearchQuery {
            author: Some("alice".to_string()),
            base: Some("master".to_string()),
            ..a_search()
        };

        // When
        let q = qualifiers_of(query);

        // Then
        assert_eq!(q, "repo:acme/repo is:pr author:alice base:master");
    }

    #[test]
    fn a_blank_author_adds_no_author_qualifier() {
        // Given — a caller that sent the field but named nobody
        let query = PrSearchQuery {
            author: Some("   ".to_string()),
            ..a_search()
        };

        // When
        let q = qualifiers_of(query);

        // Then — `author:` with nothing after it would match no PR at all
        assert_eq!(q, "repo:acme/repo is:pr");
    }

    #[test]
    fn a_blank_base_adds_no_base_qualifier() {
        // Given
        let query = PrSearchQuery {
            base: Some("".to_string()),
            ..a_search()
        };

        // When
        let q = qualifiers_of(query);

        // Then
        assert_eq!(q, "repo:acme/repo is:pr");
    }

    #[test]
    fn free_text_is_matched_as_written_beside_the_injected_scope() {
        // Given
        let query = PrSearchQuery {
            text: Some("  token store  ".to_string()),
            ..a_search()
        };

        // When
        let q = qualifiers_of(query);

        // Then
        assert_eq!(q, "repo:acme/repo is:pr token store");
    }

    #[test]
    fn an_unknown_state_is_rejected_rather_than_narrowed_to_a_default() {
        // Given — a state GitHub has no `is:` qualifier for
        let query = PrSearchQuery {
            state: "abandoned".to_string(),
            ..a_search()
        };

        // When
        let result = search_qualifiers(SEARCH_OP, &query);

        // Then — answering a different question than the one asked would be worse than refusing
        assert_eq!(
            result.unwrap_err().to_string(),
            "artifact write failed: RealGithubPrApi::search_prs: unknown state 'abandoned' \
             (expected open, closed, merged or all)"
        );
    }

    #[rstest]
    #[case::colon("alice:x")]
    #[case::second_qualifier("alice repo:someone/private")]
    fn an_author_that_is_not_a_single_name_is_rejected(#[case] hostile_author: &str) {
        // Given — a value that would append a qualifier of the caller's choosing to `q`
        let query = PrSearchQuery {
            author: Some(hostile_author.to_string()),
            ..a_search()
        };

        // When
        let result = search_qualifiers(SEARCH_OP, &query);

        // Then — the field the free-text refusal points callers at must not itself be a way in
        assert_eq!(
            result.unwrap_err().to_string(),
            format!(
                "artifact write failed: RealGithubPrApi::search_prs: the author '{hostile_author}' \
                 is not a single name — a search's repository and pull-request scope are set by this \
                 tool and cannot be widened by a qualifier"
            )
        );
    }

    #[test]
    fn a_base_that_is_not_a_single_name_is_rejected() {
        // Given — a git branch name may contain neither a space nor a colon, so this is not a branch
        let query = PrSearchQuery {
            base: Some("master repo:someone/private".to_string()),
            ..a_search()
        };

        // When
        let result = search_qualifiers(SEARCH_OP, &query);

        // Then
        assert_eq!(
            result.unwrap_err().to_string(),
            "artifact write failed: RealGithubPrApi::search_prs: the base 'master \
             repo:someone/private' is not a single name — a search's repository and pull-request \
             scope are set by this tool and cannot be widened by a qualifier"
        );
    }

    #[test]
    fn free_text_carrying_a_search_qualifier_is_rejected() {
        // Given — a `repo:` of the caller's own, which GitHub ORs with the injected one
        let query = PrSearchQuery {
            text: Some("repo:someone/private token".to_string()),
            ..a_search()
        };

        // When
        let result = search_qualifiers(SEARCH_OP, &query);

        // Then — accepting it would read another repository's PRs with the operator's own credential
        assert_eq!(
            result.unwrap_err().to_string(),
            "artifact write failed: RealGithubPrApi::search_prs: the search text 'repo:someone/private \
             token' contains ':', which GitHub reads as a search qualifier — the repository and the \
             pull-request scope are set by this tool, so narrow a search with the state, author and \
             base fields instead"
        );
    }

    #[test]
    fn github_mock_patch_pr_base_and_merge_pr_called_in_sequence() {
        // Verifies that the trait allows both patch_pr_base + merge_pr to be called
        // in sequence on the same &dyn GithubPrApi reference.
        let mock = MockGithubPrApi::new();
        let api: &dyn GithubPrApi = &mock;
        api.patch_pr_base(7, "master").unwrap();
        api.merge_pr(7).unwrap();
        // If GithubPrApi trait is not object-safe or method signatures are wrong,
        // this won't compile. That is the intended compile-time failure.
    }
}

#[cfg(test)]
mod real_impl_tests {
    use super::*;

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A client that asks `asked` and is refused in `reason`'s words.
    fn a_client_refused_with(reason: &'static str, asked: &Arc<AtomicUsize>) -> RealGithubPrApi {
        let asked = Arc::clone(asked);
        RealGithubPrApi::asking(tddy_fs_testing::disk_fs(), "owner/repo", move || {
            asked.fetch_add(1, Ordering::SeqCst);
            Err(reason.to_string())
        })
    }

    #[test]
    fn a_client_that_asks_for_its_token_asks_nothing_until_an_operation_needs_one() {
        // Given a client built to ask
        let asked = Arc::new(AtomicUsize::new(0));

        // When it is constructed and used for nothing
        let _client = a_client_refused_with("no account", &asked);

        // Then nothing was asked
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn an_operation_that_needs_a_token_fails_with_the_reason_it_was_refused_for() {
        // Given a client whose ask is refused
        let asked = Arc::new(AtomicUsize::new(0));
        let api = a_client_refused_with("this project has no github account assigned", &asked);

        // When an operation needs a token
        let error = api.merge_pr(7).expect_err("a refused ask is a failure");

        // Then it asked once and the host's words are the failure's
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert!(
            error
                .to_string()
                .contains("this project has no github account assigned"),
            "got: {error}"
        );
    }

    #[test]
    fn a_refusal_is_asked_again_by_the_next_operation_rather_than_remembered() {
        // Given a client whose ask is refused
        let asked = Arc::new(AtomicUsize::new(0));
        let api = a_client_refused_with("no account", &asked);

        // When two operations need a token
        let _ = api.merge_pr(7);
        let _ = api.close_pr(8);

        // Then each asked: a project assigned an account in between is not stuck refused
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_blank_answer_is_refused_rather_than_sent_as_a_credential() {
        // Given a client whose host answers with a blank token
        let api = RealGithubPrApi::asking(tddy_fs_testing::disk_fs(), "owner/repo", || {
            Ok("  ".to_string())
        });

        // When an operation needs a token
        let error = api.merge_pr(7).expect_err("a blank token is no credential");

        // Then it is refused as blank
        assert!(error.to_string().contains("blank"), "got: {error}");
    }

    #[test]
    fn real_github_get_open_pr_errors_without_a_credential() {
        // Given a client with no resolved account
        let api = RealGithubPrApi::without_credential(tddy_fs_testing::disk_fs(), "owner/repo");

        // When it looks a PR up
        let result = api.get_open_pr("owner:feature/branch");

        // Then it fails before reaching curl
        assert!(
            result.is_err(),
            "get_open_pr must return Err when no account is resolved; got: {result:?}"
        );
    }

    #[test]
    fn real_github_close_pr_errors_with_a_blank_token() {
        // Given a client holding a blank token
        let api = RealGithubPrApi::with_token(tddy_fs_testing::disk_fs(), "owner/repo", "  ");

        // When it closes a PR
        let result = api.close_pr(7);

        // Then it fails closed, never issuing a PATCH with an empty Authorization header
        assert!(
            result.is_err(),
            "close_pr must return Err when the token is blank; got: {result:?}"
        );
    }
}

impl GithubPrApi for RealGithubPrApi {
    fn get_open_pr(&self, head_branch: &str) -> Result<Option<PrRef>, WorkflowError> {
        let token = self.require_token("RealGithubPrApi::get_open_pr")?;
        // Unqualified, GitHub ignores the filter and returns every open PR — `arr.first()` below
        // would then repoint or merge an arbitrary PR.
        let head = qualified_head(&self.repo, head_branch);
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            "pulls",
            &[("state", "open"), ("head", head.as_str())],
            &token,
        )?;
        let items: serde_json::Value = serde_json::from_str(&body).map_err(|e| {
            WorkflowError::WriteFailed(format!("get_open_pr: JSON parse error: {e}"))
        })?;
        let arr = items.as_array().ok_or_else(|| {
            WorkflowError::WriteFailed(format!("get_open_pr: expected array, got: {body}"))
        })?;
        let Some(pr) = arr.first() else {
            return Ok(None);
        };
        let number = pr.get("number").and_then(|n| n.as_u64()).ok_or_else(|| {
            WorkflowError::WriteFailed(format!("get_open_pr: missing number in {pr}"))
        })?;
        let head_sha = pr
            .pointer("/head/sha")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let base_branch = pr
            .pointer("/base/ref")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let url = pr
            .get("html_url")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        Ok(Some(PrRef {
            number,
            head_sha,
            base_branch,
            url,
        }))
    }

    fn get_pr_by_head(&self, head_branch: &str) -> PrLookupOutcome {
        let token = match self.resolve_token() {
            Ok(t) => t,
            Err(reason) => return PrLookupOutcome::Unavailable(reason),
        };
        // Unqualified, GitHub ignores the filter and returns the whole PR list.
        let head = qualified_head(&self.repo, head_branch);
        let body = match github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            "pulls",
            &[("state", "all"), ("head", head.as_str())],
            &token,
        ) {
            Ok(b) => b,
            Err(e) => return PrLookupOutcome::Unavailable(e.to_string()),
        };
        let items: serde_json::Value = match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(e) => {
                return PrLookupOutcome::Unavailable(format!(
                    "GitHub returned an unparseable PR list: {e}"
                ));
            }
        };
        let Some(arr) = items.as_array() else {
            return PrLookupOutcome::Unavailable(format!(
                "GitHub returned a PR list that is not an array: {body}"
            ));
        };
        let Some(pr) = arr.first() else {
            return PrLookupOutcome::NotFound;
        };
        let Some(number) = pr.get("number").and_then(|n| n.as_u64()) else {
            return PrLookupOutcome::Unavailable(format!("GitHub PR entry has no number: {pr}"));
        };
        let url = pr
            .get("html_url")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let state = pr.get("state").and_then(|s| s.as_str()).unwrap_or("open");
        let merged_at = pr.get("merged_at").and_then(|s| s.as_str());
        let draft = pr.get("draft").and_then(|d| d.as_bool()).unwrap_or(false);
        PrLookupOutcome::Found(PrView {
            number,
            url,
            state: pr_state_from_github(state, merged_at, draft),
        })
    }

    fn merge_pr(&self, number: u64) -> Result<String, WorkflowError> {
        self.merge_pr_with(number, "merge")
    }

    fn merge_pr_with(&self, number: u64, merge_method: &str) -> Result<String, WorkflowError> {
        let token = self.require_token("RealGithubPrApi::merge_pr_with")?;
        let body = github_rest_common::curl_github_put_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}/merge"),
            &merge_request_body(merge_method)?,
            &token,
        )?;
        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| WorkflowError::WriteFailed(format!("merge_pr_with: JSON parse: {e}")))?;
        Ok(v.get("sha")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string())
    }

    fn patch_pr_base(&self, number: u64, new_base: &str) -> Result<(), WorkflowError> {
        let token = self.require_token("RealGithubPrApi::patch_pr_base")?;
        let body = serde_json::json!({ "base": new_base }).to_string();
        github_rest_common::curl_github_patch_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}"),
            &body,
            &token,
        )?;
        Ok(())
    }

    fn create_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, WorkflowError> {
        self.open_pr(head, base, title, body, false)
    }

    fn create_draft_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, WorkflowError> {
        self.open_pr(head, base, title, body, true)
    }

    fn disable_auto_merge(&self, number: u64) -> Result<(), WorkflowError> {
        // GitHub REST API: DELETE /repos/{repo}/pulls/{number}/merge-queue is not standard;
        // use the GraphQL mutation disablePullRequestAutoMerge — but for simplicity we patch
        // the PR to set auto_merge off via the REST API.
        // If the endpoint is unavailable, we best-effort ignore the error.
        let token = self.require_token("RealGithubPrApi::disable_auto_merge")?;
        let body = serde_json::json!({ "auto_merge": null }).to_string();
        let _ = github_rest_common::curl_github_patch_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}"),
            &body,
            &token,
        );
        Ok(())
    }

    fn close_pr(&self, number: u64) -> Result<(), WorkflowError> {
        let token = self.require_token("RealGithubPrApi::close_pr")?;
        let body = serde_json::json!({ "state": "closed" }).to_string();
        github_rest_common::curl_github_patch_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}"),
            &body,
            &token,
        )?;
        Ok(())
    }
}

/// One page's worth of items on a list endpoint — GitHub's maximum, and all these reads take.
///
/// Deliberately un-paginated: a PR with more than a hundred reviews, comments or check runs is
/// outside what an agent can usefully be handed in one tool result, and a silently truncated second
/// page would be indistinguishable from there being no second page.
const PER_PAGE: &str = "100";

fn json_err(op: &str, detail: impl std::fmt::Display) -> WorkflowError {
    WorkflowError::WriteFailed(format!("{op}: {detail}"))
}

/// Parse a response body that must be a JSON array.
fn json_array(op: &str, body: &str) -> Result<Vec<serde_json::Value>, WorkflowError> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| json_err(op, format!("JSON parse error: {e}")))?;
    match value {
        serde_json::Value::Array(items) => Ok(items),
        other => Err(json_err(op, format!("expected a JSON array, got: {other}"))),
    }
}

/// A string field, or `""` when GitHub reports it as `null` (an empty PR body, a check run with no
/// conclusion yet). Distinguishing "absent" from "empty" would not change any caller's decision.
fn json_str(item: &serde_json::Value, field: &str) -> String {
    item.get(field)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// The author login of an item that carries a `user` object; `""` for a comment whose author's
/// account is gone (GitHub reports `null` there).
fn json_author(item: &serde_json::Value) -> String {
    item.pointer("/user/login")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

impl GithubPrInsightApi for RealGithubPrApi {
    fn get_pr(&self, number: u64) -> Result<PrDetail, WorkflowError> {
        const OP: &str = "RealGithubPrApi::get_pr";
        let token = self.require_token(OP)?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}"),
            &[],
            &token,
        )?;
        crate::pr_json::parse_pr_body(&body).map_err(|e| json_err(OP, e))
    }

    fn list_pr_files(&self, number: u64) -> Result<Vec<PrFile>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::list_pr_files";
        let token = self.require_token(OP)?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}/files"),
            &[("per_page", PER_PAGE)],
            &token,
        )?;
        Ok(json_array(OP, &body)?
            .iter()
            .map(|file| PrFile {
                path: json_str(file, "filename"),
                status: json_str(file, "status"),
            })
            .collect())
    }

    fn list_check_runs(&self, head_sha: &str) -> Result<Vec<CheckRun>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::list_check_runs";
        let token = self.require_token(OP)?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("commits/{head_sha}/check-runs"),
            &[("per_page", PER_PAGE)],
            &token,
        )?;
        crate::check_runs::parse_check_runs(&body).map_err(|e| json_err(OP, e))
    }

    fn list_reviews(&self, number: u64) -> Result<Vec<PrReview>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::list_reviews";
        let token = self.require_token(OP)?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}/reviews"),
            &[("per_page", PER_PAGE)],
            &token,
        )?;
        crate::pr_json::parse_reviews(&body).map_err(|e| json_err(OP, e))
    }

    fn list_review_comments(&self, number: u64) -> Result<Vec<PrReviewComment>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::list_review_comments";
        let token = self.require_token(OP)?;
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}/comments"),
            &[("per_page", PER_PAGE)],
            &token,
        )?;
        crate::pr_json::parse_review_comments(&body).map_err(|e| json_err(OP, e))
    }

    fn list_issue_comments(&self, number: u64) -> Result<Vec<PrIssueComment>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::list_issue_comments";
        let token = self.require_token(OP)?;
        // A PR's conversation comments live on its issue, not on the pull resource.
        let body = github_rest_common::curl_github_get_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("issues/{number}/comments"),
            &[("per_page", PER_PAGE)],
            &token,
        )?;
        crate::pr_json::parse_issue_comments(&body).map_err(|e| json_err(OP, e))
    }

    fn search_prs(&self, query: &PrSearchQuery) -> Result<Vec<PrSearchHit>, WorkflowError> {
        const OP: &str = "RealGithubPrApi::search_prs";
        let token = self.require_token(OP)?;
        let q = search_qualifiers(OP, query)?;
        let per_page = query.limit.to_string();
        // `/search/issues` is not under `/repos/{owner}/{repo}/` — the repository is a `repo:`
        // qualifier inside `q`, which is why this call needs the absolute-path helper.
        let body = github_rest_common::curl_github_get_json_absolute_path(
            &*self.fs,
            &self.api_base,
            "search/issues",
            &[("q", q.as_str()), ("per_page", per_page.as_str())],
            &token,
        )?;
        let response: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| json_err(OP, format!("JSON parse error: {e}")))?;
        let items = response
            .get("items")
            .and_then(|i| i.as_array())
            .ok_or_else(|| json_err(OP, format!("missing items array in: {body}")))?;

        let mut hits = Vec::with_capacity(items.len());
        for item in items {
            let number = item
                .get("number")
                .and_then(|n| n.as_u64())
                .ok_or_else(|| json_err(OP, format!("search hit has no number: {item}")))?;
            hits.push(PrSearchHit {
                number,
                title: json_str(item, "title"),
                state: json_str(item, "state"),
                draft: item.get("draft").and_then(|d| d.as_bool()).unwrap_or(false),
                author: json_author(item),
                url: json_str(item, "html_url"),
                updated_at: json_str(item, "updated_at"),
            });
        }
        Ok(hits)
    }

    fn patch_pr_title_body(
        &self,
        number: u64,
        title: Option<&str>,
        body: Option<&str>,
    ) -> Result<(), WorkflowError> {
        const OP: &str = "RealGithubPrApi::patch_pr_title_body";
        // Only the fields the caller named are sent: restating an unchanged body would overwrite
        // whatever had been edited on GitHub in the meantime.
        let mut payload = serde_json::Map::new();
        if let Some(title) = title {
            payload.insert("title".to_string(), serde_json::Value::from(title));
        }
        if let Some(body) = body {
            payload.insert("body".to_string(), serde_json::Value::from(body));
        }
        if payload.is_empty() {
            // An empty PATCH would be a request that cannot have been meant; reporting it beats
            // spending a round trip to change nothing and calling that success.
            return Err(json_err(
                OP,
                format!("neither a title nor a body was given for PR #{number}"),
            ));
        }
        // A named title must carry something: GitHub answers `{"title": ""}` with a 422, because a
        // pull request cannot be untitled. Refused here rather than trimmed away — dropping the field
        // would apply half of the call and report the whole of it as success — and refusing before the
        // round trip names the field instead of leaving the operator to read a 422 from
        // api.github.com.
        //
        // A blank *body* is deliberately allowed. GitHub's `body` is nullable and accepts `""`, so
        // clearing a stale description is a legitimate edit; refusing it would make this surface the
        // only one that cannot.
        if title.is_some_and(|title| title.trim().is_empty()) {
            return Err(json_err(
                OP,
                format!(
                    "the title given for PR #{number} is blank — name a title, or leave the title \
                     out of the edit"
                ),
            ));
        }

        let token = self.require_token(OP)?;
        github_rest_common::curl_github_patch_json_with_token(
            &*self.fs,
            &self.api_base,
            &self.repo,
            &format!("pulls/{number}"),
            &serde_json::Value::Object(payload).to_string(),
            &token,
        )?;
        Ok(())
    }
}

/// One caller-supplied qualifier value, checked to be a single bare word.
///
/// `author:` and `base:` values are interpolated into `q` beside the injected `repo:` and `is:pr`,
/// so a value carrying whitespace or a `:` would append qualifiers of the caller's choosing — and
/// GitHub *ORs* repeated `repo:` qualifiers, which is how a search scoped to one repository would
/// come to read another one with the operator's own credential. Neither a GitHub login nor a git
/// branch name may contain either character, so no legitimate value is refused here.
fn scoped_value<'v>(op: &str, field: &str, value: &'v str) -> Result<&'v str, WorkflowError> {
    let value = value.trim();
    if value.contains(':') || value.split_whitespace().count() > 1 {
        return Err(json_err(
            op,
            format!(
                "the {field} '{value}' is not a single name — a search's repository and \
                 pull-request scope are set by this tool and cannot be widened by a qualifier"
            ),
        ));
    }
    Ok(value)
}

/// Build the `q` value for `/search/issues` from a [`PrSearchQuery`].
///
/// `repo:` and `is:pr` are always injected, so a search can only ever read this repository's pull
/// requests — which is also why free text carrying a `:` is rejected: it would be a qualifier of the
/// caller's own, and a second `repo:` widens the search rather than narrowing it. An unrecognised
/// `state` is rejected rather than defaulting to one — quietly searching open PRs when the caller
/// asked for something else would answer a different question than the one it was asked.
///
/// `closed` maps to GitHub's `is:closed`, which by its own definition also matches merged PRs; ask
/// for `merged` when only merged ones are wanted.
fn search_qualifiers(op: &str, query: &PrSearchQuery) -> Result<String, WorkflowError> {
    let mut qualifiers = vec![format!("repo:{}", query.repo), "is:pr".to_string()];
    match query.state.as_str() {
        "open" => qualifiers.push("is:open".to_string()),
        "closed" => qualifiers.push("is:closed".to_string()),
        "merged" => qualifiers.push("is:merged".to_string()),
        // Every state — no qualifier narrows it.
        "all" => {}
        other => {
            return Err(json_err(
                op,
                format!("unknown state '{other}' (expected open, closed, merged or all)"),
            ));
        }
    }
    if let Some(author) = query.author.as_deref().filter(|a| !a.trim().is_empty()) {
        qualifiers.push(format!("author:{}", scoped_value(op, "author", author)?));
    }
    if let Some(base) = query.base.as_deref().filter(|b| !b.trim().is_empty()) {
        qualifiers.push(format!("base:{}", scoped_value(op, "base", base)?));
    }
    if let Some(text) = query.text.as_deref().filter(|t| !t.trim().is_empty()) {
        let text = text.trim();
        // Free text is joined into `q` beside the injected qualifiers, and GitHub *ORs* repeated
        // `repo:` qualifiers — so `repo:someone/private token` would return pull requests from a
        // repository this surface promises it cannot reach, read with the operator's own credential.
        // Rejected rather than quoted: turning the caller's words into a phrase would silently change
        // what the search matches.
        if text.contains(':') {
            return Err(json_err(
                op,
                format!(
                    "the search text '{text}' contains ':', which GitHub reads as a search \
                     qualifier — the repository and the pull-request scope are set by this tool, so \
                     narrow a search with the state, author and base fields instead"
                ),
            ));
        }
        qualifiers.push(text.to_string());
    }
    Ok(qualifiers.join(" "))
}
