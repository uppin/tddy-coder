# flat-t4 GH2: take the GitHub providers through a port in tddy-github/api (#flat-t4 16)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-auth` stops building `AuthServiceImpl` and the GitHub providers itself. A builder/provider port in the existing `packages/tddy-github/api` carries what `build_auth_entries*` needs (`RealGitHubProvider`, `StubGitHubProvider`, `GitHubOAuthProvider`, `LoginAdmission`, `AuthServiceImpl` construction); `tddy-daemon` wiring injects the real providers.
- Value types daemon-auth only names (`GitHubUser`, `SessionTokenSigner`, `TokenKind`, `TokenPrincipal`, `GITHUB_PROVIDER`) move to (or are re-exported by) `tddy-github/api`.

## Rows cut

P103 `tddy-daemon-auth` -> `tddy-github`.

## Boundaries

- Classes: `tddy-daemon-auth` and `tddy-github` are deep modules; `tddy-daemon` is wiring. New edge: `tddy-daemon-auth` -> `//packages/tddy-github/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**. No `tddy_core::` path is added.
- Out of scope: P135 (`tddy-daemon-rpc` -> `tddy-github`) and the other `tddy-github` callers; they keep the row until their own nodes.

- Size: `tddy-daemon-auth` and `tddy-github/api` measured at implementation; neither is near the limit. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 16 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-auth-github-port`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1549 ID1 (merged) | `tddy-accounts/api`, credential vault ports | the vault signatures `build_auth_entries*` already takes | change the accounts api |
| #1572 GH1 (open) | `tddy-github-inbox/api` (`GithubInboxReads`) | nothing; named to avoid editing the same `Cargo.toml`/`BUILD.bazel` lines twice | cut P392/P394/P405/T41/T48 |
Sequencing fact: starts after #1549 (landed); no wait on #1572.

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory `tddy_github::` uses in `packages/tddy-daemon-auth/src` (`auth.rs`, `auth/entry_parts.rs`, `account_linking_provider.rs`, `local_token.rs`, `session_identity.rs`, `github_pr_credentials.rs`): split values (stay as api values) from construction (becomes the port).
2. Extend `packages/tddy-github/api` with the value re-exports and the provider/builder port (signatures copied from the `build_auth_entries*` call sites).
3. Repoint daemon-auth to the api; `AuthServiceImpl` construction moves behind the port. Remove the `//packages/tddy-github` dep from daemon-auth's `BUILD.bazel`.
4. Inject the real providers in `tddy-daemon` wiring (and `tddy-tools-cli` where it builds the same entries).
5. Move daemon-auth's `AuthServiceImpl` suites to wiring-tests if they need the real provider; keep signer/principal unit tests on api values.
6. Delete the row file (pass 2). Guard, scoped builds, `tddy-daemon-auth` tests.

## Decisions

- The port sits in `tddy-github/api` (owner's interface), per #1572's GH2 follow-up text. Rejected: a port in daemon-auth's own api — the providers are github's to describe.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [x] `/green`: implement per `## Plan` — the `GitHubAuthPort`/`GitHubProviderChoice`
  port and the session-token value re-exports in `packages/tddy-github/api`
  (`api/auth_port.rs`), implemented by `RealGitHubAuthPort` in `tddy-github`
  (`src/auth_port.rs`); `tddy-daemon-auth` repointed to the api and its builders take
  the port, injected by `tddy-daemon` wiring; the sign-in RPC suites moved to
  `whole/wiring-tests`, the resolver/storage suites inject a test double. No local
  compilation was run (orchestrator constraint): `rustfmt --check`, `git diff --check`
  and `scripts/cargo-lock.ts` pass locally; guard, scoped builds and tests are CI's to
  quote (`#forcebuild` withheld for orchestrator staggering).
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
  - CI fix round (dispatch 52550460610): rebased onto `c620353e5` (#1572) by hand, no
    conflicts. Added `#[async_trait]` to the three `NoService: RpcService` test doubles
    (`src/test_port.rs`, `auth_storage_posture_warning_acceptance.rs`,
    `vault_lifetime_config_acceptance.rs`) — E0195 against the `#[async_trait]` trait.
    Added the missing `tddy-github` dep (Cargo + BUILD + Cargo.lock) to
    `tddy-worktree-service/whole/wiring-tests`, whose `remote_git_livekit_support`
    names `tddy_github::RealGitHubAuthPort` — E0433. `#forcebuild` withheld again for
    orchestrator staggering; wrap waits on that green.
