# flat-t4 14: tddy-git and tddy-github-inbox behind ports, and the GitHub test edges (#flat-t4 14)

**Type**: Refactor
**Complexity**: 5/5 (5 rows, 2 new apis, 1 new tests-only part, 1 part extended, 9 crates touched)

## Responsibility

`tddy-work-queue` calls five `git` plumbing functions of `tddy-git`, which spawn git, so they cannot go into an api. They
go behind a port, `GitPlumbing`, in a new `tddy-git/api`. `tddy-git` implements it with the unit struct `GitCli`, and the
callers pass it in. The one pure ref-name rule (`local_branch_name_for_remote`) moves into the api.
`tddy-work-queue` and `tddy-worktree-service` read PRs through the concrete `GithubInbox`, which keeps state and does I/O.
Its value types and a port, `GithubInboxReads`, go into a new `tddy-github-inbox/api`. `GithubInbox` implements the port,
and both callers take `dyn GithubInboxReads`. The suites that need the real git plumbing or the real inbox move to
`whole/wiring-tests` parts. Their bodies are unchanged except for the `use` paths and the call lines named below.
Two test-only edges into `tddy-github` close in place: a test-local provider double (T41), and a client-builder closure (T48).

## Rows cut

P392 tddy-work-queue→tddy-git · P394 tddy-work-queue→tddy-github-inbox · P405 tddy-worktree-service→tddy-github-inbox ·
T41 tddy-telegram-control→tddy-github · T48 tddy-tools→tddy-github

## Boundaries

- **Restored, not cut: P103 (daemon-auth→github) and P341 (session-worktree→git).** See Decisions. Proposed as follow-ups
  GH2 and GT1.
- Out of scope: P134/P136 (daemon-rpc→git/inbox) and P294 (session-lifecycle→inbox). Those crates keep the concrete types.
  They change only at the call sites in step E.
- Lines (lines.py, prod/tests): work-queue 5454/5166 (−~2900 tests), worktree-service 6115/8080 (−~370 tests),
  github-inbox 1239/847 (−~110 prod), tddy-git 2069/1539. New: tddy-git:api ~60, github-inbox:api ~150, work-queue
  wiring-tests 0/~3000. daemon-rpc is already over the limit (25496). It gains ~5 lines, and its split is tracked
  elsewhere. No treatment is needed.

## Dependencies

- **SE2 #1547** (lands first): it moves `count_divergence` into `tddy-git` (divergence.rs:13) and work-queue calls it at
  chain_health_reads.rs:84. It also moves `tddy-workflow-recipes/tests/pr_stack_*` into `tddy-work-queue/tests/`.
  Lines below are master d1220694c. For the files SE2 changes, they are SE2's head ee27dbd88, which keeps their line
  numbers. **[G] starts after #1547 has landed**, rebased on master. If it has not landed, stop and ask the orchestrator.
- **LK1 #1546** (lands first): it creates `packages/tddy-worktree-service/whole/wiring-tests` and adds `tddy-github/api` and
  `tddy-github-session-token` to telegram-control. Steps D3 and F1 run after #1546 has landed. If it has not, stop and ask.
- ID1 #1549 touches no file of this plan.

## Plan

**A. `tddy-git/api` (new): the port**
A1. Create `packages/tddy-git/api/` like `packages/tddy-discovery/api`. BUILD.bazel:
`tddy_rust_api(crate_name = "tddy_git", deps = ["//packages/tddy-git-exec/contract:tddy-git-exec-contract"])`.
`lib.rs` is `#[path = "mod.rs"] pub mod api;` with a doc header. `mod.rs` declares `mod plumbing; mod refs;` and
`pub use plumbing::GitPlumbing; pub use refs::local_branch_name_for_remote;`.
A2. `api/refs.rs`: refs.rs:27–38 (doc, `#[must_use]`, `pub fn local_branch_name_for_remote<'a>(reference: &'a str, remote: &str) -> &'a str`)
moved verbatim. In src/refs.rs, put `pub use tddy_git_api::api::local_branch_name_for_remote;` there (`local_branch_name`
at :23 still calls it).
A3. `api/plumbing.rs`: `pub trait GitPlumbing: Send + Sync`. It imports `std::path::{Path, PathBuf}`, `std::process::Output`
and `tddy_git_exec_contract::GitProgram`. Each method replaces a free function of tddy-git:
- `fn detect_default_remote_name(&self, git: &GitProgram, repo_root: &Path) -> Option<String>;` (remote.rs:431).
- `fn worktree_path_for_branch(&self, git: &GitProgram, repo_root: &Path, branch: &str) -> Option<PathBuf>;` (worktree.rs:284–288).
- `fn checked_out_branch_name(&self, git: &GitProgram, worktree_dir: &Path) -> Result<Option<String>, String>;` (rev.rs:60–63).
- `fn run_remote_git(&self, git: &GitProgram, dir: &Path, args: &[&str], what: &str) -> Result<Output, String>;` replaces
  the pair `remote_git_command(git, repo_root, &GitRemoteSshEnv::ambient()) -> Result<Command, String>` (remote_process.rs:58–62)
  + `.args(args)` + `run_bounded_remote_git(command: Command, what: &str) -> Result<Output, String>` (remote_process.rs:68).
- `fn count_divergence(&self, git: &GitProgram, repo_root: &Path, base_sha: &str, head_sha: &str) -> Result<(u32, u32), String>;`
  (SE2's divergence.rs:13–18).
A4. New `src/plumbing.rs`: `#[derive(Debug, Clone, Copy, Default)] pub struct GitCli;` and `impl GitPlumbing for GitCli`.
Each method calls the free function by path (`crate::detect_default_remote_name(git, repo_root)`, …). `run_remote_git`
is `let mut command = crate::remote_git_command(git, dir, &crate::GitRemoteSshEnv::ambient())?; command.args(args); crate::run_bounded_remote_git(command, what)`.
src/lib.rs: `pub use tddy_git_api::api;` at the top, plus `mod plumbing; pub use plumbing::GitCli;`.
packages/tddy-git/BUILD.bazel: `has_api = True`. Root BUILD.bazel package list: `"tddy-git/api",` before
`"tddy-git-exec/contract",` (:336).

**B. `tddy-github-inbox/api` (new): values and the port**
B1. Create `packages/tddy-github-inbox/api/`. BUILD.bazel: `tddy_rust_api(crate_name = "tddy_github_inbox",
crates = ["tokio"], deps = ["//packages/tddy-github/api:api"], proc_macro_crates = ["async-trait"])`. `lib.rs` as A1.
`mod.rs`: `mod reads; mod values;`, `pub use reads::{GithubInboxReads, StackWatchGuard};`,
`pub use values::{Cached, EventKind, InboxError, InboxEvent, InboxSubscription, PrCommit, PrConversation, RowKey};`,
`pub use tddy_github_api::api::trunk_feed::RepoSlug;`.
B2. `api/values.rs`: from src/lib.rs, verbatim with docs and derives: `EventKind` (:63–77), `RowKey` (:78–106), `Cached<T>`
(:107–114), `PrConversation` (:115–122), `PrCommit` (:123–133), `InboxEvent` (:134–141), `InboxError` (:142–152),
`InboxSubscription` and its impl (:158–177). Imports: `tddy_github_api::api::pr_api::{PrIssueComment, PrReview, PrReviewComment}`,
`tddy_github_api::api::trunk_feed::RepoSlug` and `tokio::sync::mpsc`. Add one constructor to the impl:
`pub fn new(receiver: mpsc::UnboundedReceiver<InboxEvent>) -> Self { Self { receiver } }`.
B3. `api/reads.rs`: `pub type StackWatchGuard = Box<dyn Send>;` (dropping it ends the watch, as `StackWatch`'s Drop does at
lib.rs:49). And `#[async_trait] pub trait GithubInboxReads: Send + Sync`, each method copied from `impl GithubInbox`:
`fn subscribe(&self, repo: &RepoSlug, kinds: &[EventKind]) -> InboxSubscription;` (:231);
`async fn pr(&self, repo: &RepoSlug, number: u64) -> Result<Cached<PrDetail>, InboxError>;` (:268);
`async fn pr_for_head(&self, repo: &RepoSlug, branch: &str) -> Result<Cached<Option<PrDetail>>, InboxError>;` (:277–281);
`fn peek_pr_for_head(&self, repo: &RepoSlug, branch: &str) -> Option<Cached<Option<PrDetail>>>;` (:293–297);
`async fn checks_at(&self, repo: &RepoSlug, sha: &str) -> Result<Cached<Vec<CheckRun>>, InboxError>;` (:310–314);
`async fn conversation(&self, repo: &RepoSlug, number: u64) -> Result<Cached<PrConversation>, InboxError>;` (:325–329);
`async fn pr_commits(&self, repo: &RepoSlug, number: u64, head_sha: &str) -> Result<Cached<Vec<PrCommit>>, InboxError>;` (:338–343);
`async fn stack(&self, repo: &RepoSlug, number: u64) -> Result<Cached<GithubStack>, InboxError>;` (:355–359, `GithubStack` from
`tddy_github_api::api::stacks`); `fn watch_stack(&self, repo: &RepoSlug, number: u64, now_unix_ms: u64) -> StackWatchGuard;`
(:372, which returns `StackWatch`).
B4. src/lib.rs: delete the moved items. Add `pub use tddy_github_inbox_api::api;` and
`pub use api::{Cached, EventKind, GithubInboxReads, InboxError, InboxEvent, InboxSubscription, PrCommit, PrConversation, RowKey, StackWatchGuard};`.
Every `crate::X` inside the crate (feed.rs:15, repo.rs:13, rows.rs:19, subscriptions.rs:5) keeps resolving. Trim the
lib.rs:31 import to what is still used. `RepoReaders`, `StepReport`, `StackWatch`, `GithubInbox`, `paths` and both consts stay.
subscriptions.rs:40 `InboxSubscription { receiver }` → `InboxSubscription::new(receiver)`. New `src/reads.rs` (`mod reads;`):
`#[async_trait] impl GithubInboxReads for GithubInbox`. Each method calls the inherent one by path (`GithubInbox::pr(self, repo, number).await`).
`watch_stack` is `Box::new(GithubInbox::watch_stack(self, repo, number, now_unix_ms))`. BUILD.bazel: `has_api = True`.
Root BUILD.bazel package list: `"tddy-github-inbox/api",` after `"tddy-github/api",` (:343).

**C. tddy-work-queue (P392, P394)**
C1. Imports: chain_health.rs:8, chain_health_reads.rs:11, inbox_reads.rs:13 and lineage.rs:15 `tddy_github_inbox::{…}` →
`tddy_github_inbox_api::api::{…}`, with `GithubInbox` → `GithubInboxReads`. Every `inbox: &GithubInbox` →
`inbox: &dyn GithubInboxReads`: chain_health_reads.rs:31, :51, :95, :122; lineage.rs:128, :172; inbox_reads.rs:23, :54, :105, :142.
C2. lineage.rs:62 → `tddy_git_api::api::local_branch_name_for_remote(integration_base_ref, "origin")`. pull_base.rs:135 the same.
C3. git_ops.rs: `rebase_onto(git, repo_root, new_base, old_base, branch)` (:46–52) gets `plumbing: &dyn GitPlumbing` as its 2nd
parameter. :54 → `plumbing.worktree_path_for_branch(git, repo_root, branch)`, :61 → `plumbing.checked_out_branch_name(git, &worktree)`.
`fetch_ref(git, dir, remote, branch)` (:165–170) gets the same 2nd parameter. :171–174 →
`match plumbing.run_remote_git(git, dir, &["fetch", "--quiet", remote, refspec.as_str()], &format!("git fetch {remote} {refspec}")) {`
(the `Ok`/`Err` arms are unchanged). The :97 doc link → `[GitPlumbing::detect_default_remote_name]`.
C4. commit_flow.rs: struct field `plumbing: Arc<dyn GitPlumbing>` after `git` (:77). `CommitFlow::new(git: GitProgram, repo_dir: impl Into<PathBuf>)`
(:93) → `new(git: GitProgram, plumbing: Arc<dyn GitPlumbing>, repo_dir: impl Into<PathBuf>)`. `fetch` (:104–120) →
`match self.plumbing.run_remote_git(&self.git, &self.repo_dir, &["fetch", "origin", "--prune", "--quiet"], "git fetch origin")`
(arms unchanged). `shared_for(git: &GitProgram, repo_dir: &Path)` (:412) → `shared_for(git: &GitProgram, plumbing: &Arc<dyn GitPlumbing>, repo_dir: &Path)`,
and :422 → `CommitFlow::new(git.clone(), Arc::clone(plumbing), repo_dir)`.
C5. chain_health_reads.rs: `queue_chain_health(git, inbox, repo, queue, line, repo_root)` (:120–127) gets
`plumbing: &Arc<dyn GitPlumbing>` as its 2nd parameter, and :130 → `shared_for(git, plumbing, root)`. `behind_of` (:49–57) has 7
parameters. Replace `git` and `repo_root` with one `at: GitAt<'_>`, using a new private
`struct GitAt<'a> { git: &'a GitProgram, plumbing: &'a Arc<dyn GitPlumbing>, repo_root: Option<&'a PathBuf> }`. Its body starts
`let repo_root = at.repo_root?.clone();`. :69 → `let git = at.git.clone(); let plumbing = Arc::clone(at.plumbing);` and
:84 → `plumbing.count_divergence(&git, &repo_root, &base_sha, &head_sha)`. The call at :150–158 passes
`GitAt { git, plumbing, repo_root: repo_root.as_ref() }`.
C6. item_ops/repoint.rs: `repoint_work_item` (:44–52) already has 7 parameters. Add `pub struct RepointRequest<'a> { pub node_id: &'a str, pub default_branch: &'a str, pub target_base_branch: Option<&'a str> }`
(modelled on `PullBaseRequest`). The signature becomes
`repoint_work_item(git: &GitProgram, plumbing: &dyn GitPlumbing, session: &SessionWorkQueue<'_>, repo_root: &Path, request: &RepointRequest<'_>, gh: &dyn GithubPrApi)`,
and the body opens with `let &RepointRequest { node_id, default_branch, target_base_branch } = request;`. :191 →
`rebase_onto(git, plumbing, repo_root, …)` and :207 → `plumbing.detect_default_remote_name(git, repo_root)`. item_ops/mod.rs:38 →
`pub use repoint::{repoint_work_item, RepointRequest};`.
C7. item_ops/pull_base.rs: `pull_base_into_node_branch(git, session, repo_root, request)` (:96–101) gets `plumbing: &dyn GitPlumbing`
2nd. :133, :140 and :151 call `plumbing.<same name>(git, …)`. :182 → `git_ops::fetch_ref(git, plumbing, &worktree, &remote, base_branch)`.
C8. tests/user_session_spawn_guard.rs: delete the two `ALLOWED` entries whose `code` starts `let mut cmd = tddy_git::remote_git_command(`
(:31–35, :46–50). Their spawn now runs inside `GitCli`.
C9. BUILD.bazel deps: `//packages/tddy-git` → `//packages/tddy-git/api:api`, and `//packages/tddy-github-inbox` →
`//packages/tddy-github-inbox/api:api`. Cargo.toml: drop `tddy-git` and `tddy-github-inbox` (:10, :13). The apis are
Bazel-only. Cargo.lock: drop both from tddy-work-queue's list.
C10. tests/chain_health_unit.rs:4 → `use tddy_github_inbox_api::api::PrCommit;`.

**D. Tests that need the real plumbing or inbox move**
D1. New part `packages/tddy-work-queue/whole/wiring-tests` (package `tddy-work-queue-whole-wiring-tests`, class
`wiring_tests_only`), built like packages/tddy-host-roster/whole/wiring-tests: `testonly = True`, `lib = False`. Register it in
the root Cargo.toml members (:75 style), the root BUILD.bazel cargo-files group (:270 style) and package list (:360 style),
and crates.json (:402 style). Its dev_deps: `tddy-work-queue`, `tddy-git`, `tddy-git/api:api`, `tddy-github-inbox`,
`tddy-github-inbox/api:api`, `tddy-github/api:api`, `tddy-changeset/api:api`, `tddy-changeset/fixtures`,
`tddy-session-store/api:api`, `tddy-service-interface`, `tddy-git-exec/contract`, `tddy-fs-testing`,
`tddy-sandbox-fixtures`, `tddy-workspace-bins`. Its Cargo dev-dependencies: async-trait, pretty_assertions, rstest,
tempfile, tokio (as work-queue's), plus those path crates. Set
`test_compile_data = ["//packages/tddy-work-queue:tddy-work-queue-cargo-files"]` for the `common` module.
D2. Move, with `git mv`: tests/commit_flow_acceptance.rs, bounded_queue_fetch.rs, queue_fetch_batch_mode.rs and
`queue_fetch_fixture/`; pr_stack_pull_base_acceptance.rs (its `mod common;` becomes
`#[path = "../../../tests/common/mod.rs"] mod common;`); pr_stack_repoint_acceptance.rs, pr_stack_repoint_dead_end_acceptance.rs;
lineage_through_inbox_acceptance.rs, chain_health_reads_acceptance.rs, group_rollup_through_inbox_acceptance.rs and
inbox_reads_acceptance.rs. The in-crate tests `rebase_onto_succeeds_for_clean_rebase` and
`rebase_onto_returns_err_and_aborts_on_conflict` (src/git_ops/tests.rs:305–475) and all of src/git_ops/tests/node_worktree_rebase.rs
move to `whole/wiring-tests/tests/node_rebase_acceptance.rs`, with a copy of `init_repo_with_commit` (tests.rs:217–260, which
`merge_base_returns_…` keeps using). Delete tests.rs:476 `mod node_worktree_rebase;` and that file. `crate::`/`super::` →
`tddy_work_queue::`. If a moved test reaches a non-`pub` item, stop and report.
D3. (After #1546.) Move packages/tddy-worktree-service/tests/pull_request_view_acceptance.rs into LK1's
`packages/tddy-worktree-service/whole/wiring-tests/tests/`, adding dev_deps `tddy-github-inbox` and `tddy-github-inbox/api:api`.
Its `PullRequestSite` (:272–275) already writes `self.0.clone()`, so it coerces unchanged.
D4. Call lines in the moved suites: `CommitFlow::new(g, c)` → `CommitFlow::new(g, Arc::new(tddy_git::GitCli), c)`;
`fetch_ref(g, …)`/`rebase_onto(g, …)`/`pull_base_into_node_branch(g, …)` → `(g, &tddy_git::GitCli, …)`;
`repoint_work_item(g, s, r, id, def, target, gh)` → `repoint_work_item(g, &tddy_git::GitCli, s, r, &RepointRequest { node_id: id, default_branch: def, target_base_branch: target }, gh)`;
`queue_chain_health(g, inbox, …)` → `queue_chain_health(g, &(Arc::new(tddy_git::GitCli) as Arc<dyn GitPlumbing>), inbox, …)`.
Where a suite holds `Arc<GithubInbox>` and passes `&inbox` to a `&dyn GithubInboxReads` parameter, write `&*inbox`.

**E. Callers outside the rows (signature fallout)**
E1. daemon-rpc lib.rs after :35: `pub(crate) fn git_plumbing() -> std::sync::Arc<dyn tddy_git_api::api::GitPlumbing> { std::sync::Arc::new(tddy_git::GitCli) }`
(interim wiring through row P134, listed in plans/CZ). BUILD.bazel deps add `//packages/tddy-git/api:api` and
`//packages/tddy-github-inbox/api:api`. Call sites: git_work.rs:406 and queue_ports.rs:210 → `rebase_onto(<git>, &*crate::git_plumbing(), …)`.
pull_base_rpc.rs:64 adds `let plumbing = crate::git_plumbing();`, and :67 passes `&*plumbing` 2nd. repoint_rpc.rs:161 →
`repoint_work_item(<git>, &*crate::git_plumbing(), &SessionWorkQueue{…}, &repo_root, &RepointRequest { node_id: &node_id, default_branch: &default_branch, target_base_branch: target_base_branch.as_deref() }, &gh)`.
work_queue/commit_flow.rs:93 → `commit_flow::shared_for(git, &crate::git_plumbing(), &site.repo_root)`. queue_legs.rs:93 and
status_stream.rs:110 pass `&crate::git_plumbing()` 2nd.
E2. `PullRequestSite.inbox` becomes `Arc<dyn GithubInboxReads>` (step F2). daemon-rpc stack_follow.rs:24 drops
`GithubInbox, StackWatch` from the import (the test module :844/:877 still names `GithubInbox`: import it there) and adds
`use tddy_github_inbox_api::api::{GithubInboxReads, StackWatchGuard};`. :173 and :253 `HashMap<u64, StackWatch>` →
`HashMap<u64, StackWatchGuard>`. :270 `inbox: Arc<GithubInbox>` → `Arc<dyn GithubInboxReads>`. :906 `Arc::clone(&self.inbox)` →
`self.inbox.clone()`. status_stream_wake_unit_tests.rs:64 → `self.inbox.clone()`. session-lifecycle svc_trunk_watch_wiring.rs:459 →
`watching.inbox.clone()`, and :479 → `pull_request_summary(&*watching.inbox, &repo, branch)`.

**F. tddy-worktree-service (P405)**
F1. pull_request_view.rs:8–10 → `use tddy_github_inbox_api::api::{EventKind, GithubInboxReads, InboxError, InboxEvent, PrConversation, RepoSlug, RowKey};`.
F2. :21 `pub inbox: Arc<GithubInbox>` and :263 `inbox: Arc<GithubInbox>` → `Arc<dyn GithubInboxReads>`. :59, :159, :168, :244
`inbox: &GithubInbox` → `&dyn GithubInboxReads`.
F3. BUILD.bazel `//packages/tddy-github-inbox` → `//packages/tddy-github-inbox/api:api`. Drop Cargo.toml :27–28 and the
Cargo.lock entry.

**G. T41, T48: the two test edges into tddy-github**
G1. (After #1546.) telegram-control tests/telegram_github_link.rs: `use tddy_github::{GitHubUser, StubGitHubProvider};` →
`use tddy_github_api::api::provider::{DeviceLoginPoll, DeviceLoginStart, GitHubOAuthProvider};` and
`use tddy_github_session_token::GitHubUser;`. In `stub_github_exchange_maps_stub_login_for_telegram`, the `stub` (built at
:152–161 on master) becomes a test-local `struct AGitHubCompletingOneCode { code: &'static str, user: GitHubUser }`.
It is modelled on `AProviderCompletingAs` (tddy-telegram telegram_github_link.rs:339–385). `authorize_url` returns
`("https://github.invalid/authorize", "state")`. `exchange_code` returns the user only for `(self.code, "state")`, else
`Err`. The device methods return `Err`, and `issues_usable_access_token` is `false`. The call passes `&stub`, and the
assertions are unchanged. BUILD.bazel: drop dev_dep `//packages/tddy-github`. Cargo.toml: drop dev `tddy-github` (:73) and
its Cargo.lock entry.
G2. tddy-tools src/github_credential.rs: delete :15–16 (`#[cfg(test)] use tddy_github::pr_api::RealGithubPrApi;`).
`github_api_for(fs, repo, socket) -> Result<RealGithubPrApi, String>` (:53–66) →
`#[cfg(test)] pub(crate) fn github_api_for<C>(socket: Option<&Path>, client_for: impl FnOnce(String) -> C) -> Result<C, String> { Ok(client_for(github_token_from(socket)?)) }`.
Tests :160 and :176 → `github_api_for(Some(&socket), |token| token)`. :167 is unchanged, and :183 →
`assert_eq!(api, Ok("ghp_project_account".to_string()))`. BUILD.bazel: drop dev_dep `//packages/tddy-github` (:32).
Cargo.toml: drop dev `tddy-github` and its comment (:79–80), and the Cargo.lock entry.

**Existing paths callers write (proved reachable):** `tddy_github_api::api::{pr_api, provider, stacks, trunk_feed}` —
github api/mod.rs:15, :17, :18, :19 (`pub mod`), defining `PrDetail` pr_api.rs:121, `CheckRun` :150, `PrReview` :178,
`PrReviewComment` :195, `PrIssueComment` :209, `GitHubOAuthProvider` provider.rs:11, `DeviceLoginStart` :57,
`DeviceLoginPoll` :70, `GithubStack` stacks.rs:12, `RepoSlug` trunk_feed.rs:33. `tddy_github_session_token::GitHubUser` —
session-token lib.rs:28–29 (`pub use claims::{GitHubUser, …}`). `tddy_git_exec_contract::GitProgram` — contract
src/lib.rs:14. `tddy_git::GitCli` and `tddy_git_api::api::*` and `tddy_github_inbox_api::api::*` are new (A, B).

**H. Contract**: rows deleted in commit 2. Build order: A, B, C, F, E, D, G.

## Verification

Per node-brief Gates. `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all`. A `-Dwarnings` build of
every target of tddy-git (+api), tddy-github-inbox (+api), tddy-work-queue (+whole/wiring-tests), tddy-worktree-service
(+whole/wiring-tests), tddy-telegram-control and tddy-tools. Then tddy-session-lifecycle and tddy-daemon-rpc, about 10
targets per command, with an expunge before each. The touched packages' structure tests, including work-queue's
`user_session_spawn_guard`. `bash scripts/run-ci-script-checks.sh`. rustfmt `--check` on the changed .rs files.

## Decisions

- **P103 restored.** daemon-auth builds `AuthServiceImpl` and the real and stub providers itself (auth.rs:518–550,
  auth/entry_parts.rs:18–65, account_linking_provider.rs:23–33). A cut puts a builder port in `tddy-github/api`, threads it
  through `build_auth_entries*` (callers in daemon-rpc, session-lifecycle, worktree-service, tools-cli-tests, tddy-daemon)
  and moves daemon-auth's `AuthServiceImpl` suites to wiring-tests. ID1 #1549 (steps C/D) and LK1 #1546 are rewriting the
  same functions now. A third rewrite in flight would conflict three ways. Follow-up **GH2**: "daemon-auth takes the GitHub
  providers and the `auth.AuthService` builder through a port in tddy-github/api, tddy-daemon injects them". Planned after
  ID1 lands.
- **P341 restored.** session-worktree is the session layer over tddy-git. It calls about 20 tddy-git functions
  (`create_worktree_with_retry`, the `fetch_*`, `validate_*_integration_base_ref`, …) and re-exports all of tddy-git
  (`pub use tddy_git::*`, worktree.rs:11) to about 10 deep crates and every `tddy_core::worktree::…` path. A cut is a
  ~20-method port through every `setup_worktree_*` signature: its own cascade. Follow-up **GT1**: "session-worktree takes a
  git port. Drop `pub use tddy_git::*` and point its callers at tddy-git or the port". GT1 can extend A's `GitPlumbing`.
- **A port, not moved functions (P392).** The five functions spawn git, so none can go into an api. `GitCli` is a unit
  struct over the free functions, so no state moves. `run_remote_git` folds `remote_git_command` + `run_bounded_remote_git`,
  because both callers build the command, add args and run it with the ambient ssh env.
- **The spawn-guard entries for `remote_git_command` go.** The two sites now call the port. The in-process remote git runs
  inside tddy-git's `GitCli` (still the same `tddy-userd` debt), and the stale-entry test requires their removal.
- **`RepointRequest` and `GitAt`**: `repoint_work_item` and `behind_of` already have 7 parameters, and clippy's
  `too_many_arguments` forbids an 8th.
- **`StackWatchGuard = Box<dyn Send>`**: `StackWatch` holds the repository's inbox state, so it cannot be an api type. The
  port hands back an opaque guard whose drop ends the watch.
- **T41: a test-local provider double** in place of `StubGitHubProvider`, as tddy-telegram's own test already does. The
  stub's behaviour is tested in tddy-github.
- **T48: a client-builder closure.** `github_api_for` is `#[cfg(test)]` and only built a `RealGithubPrApi`, which
  `with_token` builds infallibly. The tests now assert that the host's token reaches the builder.
- Interim wiring: daemon-rpc's `git_plumbing()` builds `tddy_git::GitCli` through row P134. It is listed in plans/CZ, and the
  node that cuts P134 removes it. No `tddy_core::` path is added, and no new external crate.
