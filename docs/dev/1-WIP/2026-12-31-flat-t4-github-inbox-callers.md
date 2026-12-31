# flat-t4 n41: the callers of `tddy-github` and its inbox on their apis (#flat-t4 41)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` name only `tddy-github/api`,
  `tddy-github/session-token` and `tddy-github-inbox/api`.
- `tddy-daemon` builds what does the work: the REST clients (one per caller token), the two conditional transports, the
  inbox, and the probe that asks GitHub whose a token is. It hands them in through ports.
- No behaviour changes in a daemon: it attaches exactly what the callers built for themselves.

## Rows cut

| Row | From | To |
|---|---|---|
| P17 | `tddy-agent-launch` | `tddy-github` |
| P135 | `tddy-daemon-rpc` | `tddy-github` |
| P136 | `tddy-daemon-rpc` | `tddy-github-inbox` |
| P293 | `tddy-session-lifecycle` | `tddy-github` |
| P294 | `tddy-session-lifecycle` | `tddy-github-inbox` |

None of the node's rows is left out.

## Boundaries

- New edges: the callers -> the two apis and the `session-token` library, as far as each names them;
  `tddy-daemon` -> `tddy-github-inbox`, `tddy-github/api` and `tddy-github-inbox/api` (it is wiring);
  the wiring-test parts that compile the callers' `tests/*/mod.rs` -> `tddy-github/session-token`. No external crate is
  new.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; every proto; the REST, `gh` and inbox code itself
  apart from the `impl` lines of the new ports; P79 (`tddy-coder` -> `tddy-github`, node n54b).
- `tddy-daemon-rpc/whole/wiring-tests` and `tddy-session-lifecycle/whole/*` are `wiring_tests_only`. They keep
  `tddy-github` where they use it.
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-agent-launch` | 36,144 / 20,991 (over the limit) | 36,140 / 21,020 |
| `tddy-daemon-rpc` | 25,670 / 40,200 (over the limit) | 25,690 / 40,220 |
| `tddy-session-lifecycle` | 20,088 / 44,916 (over the limit) | 20,120 / 45,050 |
| `tddy-daemon` | 6,883 / 18,029 (over the limit) | 6,990 / 18,029 |
| `tddy-github` | 2,312 / 2,236 | 2,325 / 2,215 |
| `tddy-github/api` | 655 / 0 | 675 / 0 |
| `tddy-github-inbox` | 1,211 / 847 | 1,205 / 847 |
| `tddy-github-inbox/api` | 138 / 0 | 175 / 0 |

  Treatment of the four over the limit: none. The callers get type changes; `tddy-daemon` gets one file of wiring.

## Placement

**Streak:** `#flat-t4`, node 41
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/github-inbox-callers`
**Why standalone:** both apis are on `master`, and the node map gives it no open need.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1620 (n52, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`, `exec_tool.rs`, `families.rs`, `runtime/mount.rs` (the same builder chain); `BUILD.bazel` of `tddy-daemon-rpc` and `tddy-session-lifecycle`; manifests of `tddy-daemon-rpc/whole/wiring-tests`; `Cargo.lock` |
| #1624 (n66, draft; planned edits) | `handler_state.rs`, `BUILD.bazel` of `tddy-daemon-rpc`, `tddy-session-lifecycle/src/test_util.rs`, `Cargo.lock` |
| #1625 (n48, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`; `BUILD.bazel` of `tddy-daemon-rpc` and `tddy-session-lifecycle`; manifests of `tddy-daemon-rpc/whole/wiring-tests`; `Cargo.lock` |
| #1627 (n54, draft; implemented) | `Cargo.lock` only; it changes no GitHub file |

All are neighbouring lines, not the same change.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P17.json`, `P135.json`, `P136.json`, `P293.json` and `P294.json`, so `guard_test`
fails on exactly those five edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

Order: 1, 2, then 3 (P17), 4 (P135, P136), 5 (P293, P294), 6. Each of 3, 4 and 5 compiles by itself.

### 1. `tddy-github/api`

`api/conditional.rs` gains the transports as a port. `TokenSource` and
`GhApi` are in `api/trunk_feed.rs` already.

```rust
/// How GitHub is read conditionally: the two transports, each built for one credential.
pub trait ConditionalTransports: Send + Sync {
    /// `GITHUB_API_BASE` over REST, asking `token` on every read.
    fn over_rest(&self, token: TokenSource) -> Arc<dyn ConditionalRead>;
    /// The host's `gh` login.
    fn over_gh(&self, gh: Arc<dyn GhApi>) -> Arc<dyn ConditionalRead>;
}
```

`tddy-github/src/conditional.rs` implements it on a unit struct `GithubConditionalTransports`, with the two constructor
calls `svc_trunk_watch_wiring.rs` makes today: `RestConditionalRead::new(GITHUB_API_BASE, token)` and
`GhCliConditionalRead::new(gh)`.

`api/github_rest_common.rs` gains one constant, the words a 401 is reported with:

```rust
/// How a REST failure caused by a refused token is worded.
pub const REJECTED_CREDENTIAL_ANSWER: &str = "returned HTTP 401";
```

`is_rejected_credential(error: &str) -> bool` moves with its two unit tests from `tddy-github/src/github_rest_common.rs`
to its only caller, `tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs`, and compares with that constant.

### 2. `tddy-github-inbox/api`

Two items move from `src/lib.rs` unchanged, and one port is new, in `api/feed.rs`:

```rust
pub trait RepoReaders: Send + Sync {
    fn reader_for(&self, repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepReport {
    pub requests: u32,
    pub next_step_at_unix_ms: Option<u64>,
    pub rate_limit: Option<RateLimit>,
}

/// The inbox as the host that drives it holds it.
#[async_trait]
pub trait GithubInboxFeed: GithubInboxReads {
    async fn step(&self, now_unix_ms: u64) -> StepReport;
    /// The trunk feed that reads through this inbox.
    fn trunk_feed(self: Arc<Self>) -> Arc<dyn TrunkFeed>;
}
```

`GithubInbox` implements it: `step` calls the inherent method, `trunk_feed` answers `InboxTrunkFeed::new(self)`. The crate's
own suites keep the names `RepoReaders` and `StepReport` through its existing `pub use api::{..}` list.

### 3. `tddy-agent-launch` (P17)

| File | Uses | Becomes |
|---|---|---|
| `src/agent_token_renewal.rs` | `SessionTokenVerifier` | `tddy_github_session_token` |
| `src/agent_token_renewal/agent_token_renewal_tests.rs` | `GitHubUser`, `AGENT_TOKEN_TTL` | `tddy_github_session_token` |
| `tests/agent_token_file_renewal.rs` | `GitHubUser`, `SessionTokenVerifier`, `TokenPrincipal`, `AGENT_TOKEN_TTL` | `tddy_github_session_token` |
| `src/session_acting_identity.rs` | `GITHUB_API_BASE`, `user_api::fetch_authenticated_user` | leave with `default_account_identity_probe` |

- `default_account_identity_probe` moves to `tddy-daemon` (step 6).
- `SessionAccountAccess.user_probe: AccountIdentityProbe` becomes `Option<AccountIdentityProbe>`, `None` from `new` and
  `for_subject`. `with_user_probe(AccountIdentityProbe)` stays the way to give one.
- Where a derivation is needed and there is no probe, the answer is `IdentityError::DerivationFailed`, saying that this
  access was given nothing to ask GitHub with. `acting_token` never derives, so token-only accesses need no probe.

The probe reaches each access that can derive:

| Site | Gets the probe |
|---|---|
| `tddy-session-lifecycle`: `svc_session_identity_wiring.rs` (`session_account_access`, `subject_account_access`) | from the host |
| `tddy-daemon-rpc`: `exec_tool/project_home.rs`, `exec_tool/work_item_git_tools.rs`, `exec_tool/work_queue_tools/stack_tools.rs` | from the host, through the handler |
| `tddy-daemon-rpc`: `Armer::identity` in `work_queue/schedule_watch.rs`, called by `work_queue/land.rs` and `work_queue_tools/queue_legs.rs` | a new argument |
| Token only, unchanged: `project_github_token`, `svc_trunk_watch_wiring.rs`, `coding_agent_launcher.rs`, `telegram_ports.rs` | no |

`DaemonSessionHost` gets `with_account_identity_probe(self, probe: AccountIdentityProbe) -> Self`
(`svc_host_builders/svc_credential_builders.rs`), a field in `svc_host_groups.rs` and an accessor.

### 4. `tddy-daemon-rpc` (P135, P136)

**Names only.** These come from `tddy_github_api::api` or `tddy_github_session_token`:

- from the api: `GithubPrApi`, `GithubPrInsightApi`, `owner_repo_from_remote_url`, `PrRef`, `PrLookupOutcome`, `PrDetail`,
  `PrFile`, `CheckRun`, `CheckStatus`, `PrReview`, `PrReviewComment`, `PrIssueComment`, `PrSearchQuery`, `PrSearchHit`,
  `PrState`, `GithubStack`, `GithubStackApi`, `StackPull`, `ConditionalAnswer`, `ConditionalRead`, `GithubReadError`;
- from the library: `SessionTokenSigner`, `GitHubUser`, `TokenPrincipal`, `SESSION_TOKEN_TTL`,
  `Ed25519VerifyingKey`, `KeyId` (named today through `tddy_github::session_token_v2`);
- from the inbox's api: `EventKind`, `InboxError`, `RepoSlug`.

Files in `src/`: `exec_tool.rs`; `exec_tool/{automation_runner,notification_relay,work_queue_tools}.rs`,
`exec_tool/work_item_git_tools/git_work.rs`, `exec_tool/work_queue_tools/{github,group_ops,shape,tests}.rs`,
`exec_tool/work_queue_tools/group_ops/through_tool_github.rs`; `work_queue.rs`;
`work_queue/{pr_status,schedule_watch,stack_follow,status_stream,status_stream_wake_unit_tests}.rs`,
`work_queue/schedules/{evaluate,facts}.rs`. Files in `tests/`: `support/mod.rs` and the acceptance suites `cancel_actor_principal`,
`cross_daemon_session_token`, `cross_host_watch`, `group_stack_follow`, `stack_plan_tools`, `work_group_tools`,
`work_item_git_tools`. `support/mod.rs` is also compiled by `whole/wiring-tests`, which gets the library as a dependency.

**The clients.** The crate's own port `WorkQueueGithubClients` stays and becomes the only way to GitHub:

```rust
#[async_trait]
pub trait WorkQueueGithubClients: Send + Sync {
    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub>;               // as today
    fn stacks_for(&self, repo: &str, token: &str) -> Box<dyn GithubStackApi> { .. }          // as today
    /// A client that holds no credential, for a repoint that only plans.
    fn client_without_credential(&self, repo: &str) -> Box<dyn WorkQueueGithub>;
    /// The branches of the GitHub stack `branch` is in, bottom first, as `gh` in `repo_dir` tracks it.
    async fn stack_membership(&self, repo_dir: &Path, branch: &str) -> Option<Vec<String>>;
}
```

| Site | Today | Becomes |
|---|---|---|
| `work_queue_tools.rs` | `RealWorkQueueGithubClients` over `RealGithubPrApi::with_token(fs, repo, token)` | moves to `tddy-daemon` |
| `work_item_git_tools.rs`, `work_queue_tools/stack_tools.rs` | the attached clients, or the real ones | the attached clients |
| `work_queue/land.rs` (`git_env_source_for`) | always the real ones | the attached clients |
| `work_queue/repoint_rpc.rs` | `with_token` / `without_credential` | `client_for` / `client_without_credential` |
| `work_queue/lineage.rs` (`gh_stack_of`) | `gh_stack_membership(Path::new("gh"), ..)` | `stack_membership` |
| `work_queue_tools/ops/delete_cleanup_unit_tests.rs` | the real clients, never called | a stand-in |

- `RpcHandlers::attach_stack_github` stays the one injection. Its cell (`work_queue_github_cell`) is shared with
  `WorkQueueRpcHandler`, so the RPCs and the tools reach the same clients.
- With nothing attached, a call that needs GitHub is refused, saying that this host was given no GitHub. The check comes
  after the repository and the token are resolved, so today's refusals keep their text and order. `gh_stack_of` answers
  the empty list it answers for every miss, and logs an error.
- Six stand-ins implement the two new methods: `APrSeven` and `A401Github` in `work_queue_tools/tests.rs`, and those of
  `group_stack_follow`, `stack_plan_tools`, `work_group_tools` and `work_item_git_tools`.
- No suite reaches `gh_stack_of` with a branch: the items of `work_queue_lineage_rpc_acceptance` have none, and
  `work_queue_commit_flow_rpc_acceptance` does not read the graph. The refusals in `repoint_local_gh_token.rs` come before
  GitHub.

**The inbox (P136).** Production names only the api. Two unit-test modules build the real `GithubInbox`:

| Module | Becomes |
|---|---|
| `work_queue/stack_follow.rs`, `mod tests`, three tests | a scripted `GithubInboxReads` in `work_queue/scripted_inbox.rs` (`#[cfg(test)]`): `stack` answers in turn and counts its reads, `pr` answers #1110, and a test announces a `Stack` event through the subscription where it steps the inbox today |
| `work_queue/status_stream_wake_unit_tests.rs`, one test | the same double, unscripted: a read panics, as `NeverAsked` does |

The assertions stay as they are. That a changed stack is announced on the poll cadence is proved by
`tddy-github-inbox/tests/stack_rows_acceptance.rs`, which stays.

`tests/cross_daemon_session_token_acceptance.rs` builds its resolver with `RealGitHubAuthPort` and uses only
`.user_resolver`; it takes the double of step 5.

### 5. `tddy-session-lifecycle` (P293, P294)

**Names only:**

| File | Names |
|---|---|
| `connection_service/handler_state.rs` | `SessionTokenSigner` |
| `connection_service/svc_session_agent_ports/svc_session_agent_port_adapters.rs` | `TokenPrincipal` |
| `connection_service/svc_pr_watch_wiring.rs` | `CheckRun`, `CheckStatus`, `PrDetail`, `PrState`, `PrIssueComment`, `PrReview`, `EventKind`, `InboxEvent`, `InboxSubscription`, `PrConversation`, `RepoSlug`, `RowKey` |
| `connection_service/svc_trunk_watch_wiring.rs` | `ConditionalRead`, `owner_repo_from_remote_url`, `GhApi`, `GhApiOutput`, `RepoSlug`, `TrunkFeed`, `TrunkReadError`, `InboxError`, `RepoReaders` |
| `test_util/signing.rs`, `tests/agent_registry_support/mod.rs`, `tests/project_home_support/mod.rs`, `tests/antigravity_orchestrator_acceptance.rs` | `GitHubUser` |

The two `tests/*_support/mod.rs` are also compiled by `whole/jail-tests`, `whole/tools-cli-tests` and `whole/wiring-tests`,
which get the library as a dependency.

**The inbox and the transports.** `with_trunk_watch(bus, liveness, plumbing)` takes a fourth argument:

```rust
/// What the trunk and pull-request watches reach GitHub through.
pub struct TrunkGithub {
    /// Builds the host's inbox over the readers the host registers.
    pub inbox_over: Box<dyn FnOnce(Arc<dyn RepoReaders>) -> Arc<dyn GithubInboxFeed> + Send>,
    pub transports: Arc<dyn ConditionalTransports>,
}
```

- `TrunkWatching.inbox` and `HostTrunkSource.inbox` become `Arc<dyn GithubInboxFeed>`; `PrWatchWiring` takes
  `Arc<dyn GithubInboxReads>`, which has every method it calls.
- `feed_for` asks `transports.over_gh(..)` or `transports.over_rest(..)` and answers `inbox.trunk_feed()`.
- Callers of `with_trunk_watch`: `tddy-daemon/src/runtime/mount.rs`; in tests `trunk_watch_wiring_unit_tests.rs`,
  `background_vault_reads_never_prompt_acceptance.rs`, `project_home_support/mod.rs`, `trunk_watch_vaults_acceptance.rs`.
  None of the four test sites reads GitHub; they assert subscriptions and refusals.

**Doubles**, in `src/test_util/github_doubles.rs`: `a_github_never_read() -> TrunkGithub`, whose inbox and transports refuse
every read, and `NoSignInGitHub`, a `GitHubAuthPort` that completes no sign-in, as `tddy-daemon-auth/src/test_port.rs` has
it. `signing.rs` takes the second in place of `RealGitHubAuthPort`; it uses only the user resolver.

### 6. `tddy-daemon` and the manifests

- `src/runtime/github_ports.rs`, new, beside `telegram_ports.rs`: `RealWorkQueueGithubClients` as moved, plus its two new
  methods over `RealGithubPrApi::without_credential` and `gh_stack_membership(Path::new("gh"), ..)`; the probe over
  `fetch_authenticated_user(fs, GITHUB_API_BASE, token)`; and the `TrunkGithub` over `GithubInbox::new` and
  `GithubConditionalTransports`.
- `runtime/mount_host.rs`: `.with_account_identity_probe(..)` in the builder chain. `runtime/mount.rs`: the fourth argument of
  `.with_trunk_watch(..)`, and `rpc_handlers.attach_stack_github(..)` beside `attach_host_service`, before a watcher or
  follower starts.
- `BUILD.bazel` of the three callers: the implementations go; `//packages/tddy-github/api:api`,
  `//packages/tddy-github/session-token:tddy-github-session-token` and `//packages/tddy-github-inbox/api:api` come where
  named. An api has no Cargo package, so `Cargo.toml` keeps `tddy-github` and `tddy-github-inbox` where the api is named and
  gains `tddy-github-session-token`; `tddy-agent-launch` drops `tddy-github`.
- `bazel/acceptance/`: no target is added, moved or renamed.

### 7. Checks for `/green`

- `//tools/flat-dependencies:all`.
- Units of the eight packages above; `tddy-github-inbox:all`; the suites named in steps 3 to 5; the wiring-test parts built.
- By reading: `tddy-daemon` attaches the clients, the probe and the `TrunkGithub` on every path that builds a session host.

## Decisions

- **The fork: ports, with construction in `tddy-daemon`.** A client is built per caller token at run time, so a ready
  client cannot be injected; a factory can.
- **`tddy-daemon-rpc` keeps its own factory port, `WorkQueueGithubClients`.** Rejected: a `GithubClients` trait in
  `tddy-github/api`. The existing port has its injection and six stand-ins already, and nobody else would use the other.
- **The "real unless attached" default goes.** It is what holds the edge. A host with nothing attached now refuses in
  words. The daemon always attaches, so nothing changes there. This removes a fallback and adds none.
- **The same for the identity probe.** `None` is an error at the one place that asks, not a silent skip.
- **The inbox is built by a closure, not by a factory trait.** It is built once per host; a trait would be an api item with
  one method and one implementation. The transports are asked at every subscription and come in two kinds, so they are a
  port.
- **`is_rejected_credential` moves to its only caller; the api gets the constant.** The function decides something, and an
  api holds no behaviour. The wording is part of what the REST calls answer, so it belongs beside the other constants.
- **The stack follower's unit tests use a double.** They reach private items, so they cannot move to a wiring part. Lost:
  the one place where the follower and the real inbox run together. Each side is still proved against the same port.
- **One PR, no split.** It could be cut into P17, P135 + P136 and P293 + P294. All three edit the same files of
  `tddy-daemon/src/runtime`, and P17 passes its probe through the other two callers.
- **Open code issue `oversized-file-stack-follow.md`** is not worked on here: the module's production code changes imports
  only.
- **Contract self-review:** every use in the callers of the five rows, tests included, was listed by grep. Each has a line in
  steps 3 to 5 and is in an api, in the library, or behind a port. No row cascades. `guard_test`
  fails on exactly the five edges; the other three tests of `//tools/flat-dependencies` pass. Nothing else was built.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P17.json`, `P135.json`, `P136.json`, `P293.json` and `P294.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
