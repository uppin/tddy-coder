# tddy-git

Pure `git` plumbing: worktrees, branches, refs and remotes. Every function here shells out to the
`git` command line, and **none of them knows what a session is** — no `Changeset`, no workflow, no
project registry.

That is the whole point of the crate. This code spent its life inside `tddy-core/src/worktree.rs`,
where 35 dependent crates compiled 1,606 lines of git plumbing whether they touched git or not, and
two session-aware functions were enough to bind all of it to the god-crate. Splitting the two apart
leaves a dependency-free library anything in the workspace can use.

**`tddy-git` depends on no workspace crate but the `tddy-remote-shell` port**, and must not gain
another. Besides that port its dependencies are `log` and `async-trait`. A `tddy-git` that reached
back into `tddy-core` would have moved the lines without moving the
coupling — `packages/tddy-github/tests/git_plumbing_shape.rs` asserts against exactly that.

## Module layout

| Module | Owns |
|---|---|
| `refs` | branch and ref names: local-name derivation, ref validation, slugs, free branch names |
| `rev` | `git rev-parse` wrappers: resolved revisions and checked-out branch names |
| `divergence` | `count_divergence`: how many commits two revisions are behind and ahead of each other |
| `remote` | `GIT_SSH_COMMAND`, fetch, push, default-remote detection, integration-base resolution |
| `worktree` | linked worktrees under `.worktrees/`: create, reuse, find, list, remove |
| `remote_checkout`, `ssh_exec` | a session's checkout on a target, under the target user's home, run through the `tddy-remote-shell` port, and the quoting/path helpers it uses |
| `plumbing` | `GitCli`: the ports a session host is given (`HostGit` = `GitPlumbing`, `UserShellGit`, `TargetCheckouts`), each method one call of the function of the same name |

Callers that are not wiring name the ports through `tddy-git/api` and take them as values. The
`tddy-git/testing` library holds `NoGitPlumbing`, which panics on every call, and `RepoGit`, which runs
`git` against a suite's own repository for the fetch, the default base, the worktree cut and the base
commit, and panics on the rest.

The modules are private and re-exported at the root, so every item is `tddy_git::<item>`. Details
per function: [docs/architecture.md](docs/architecture.md).

`setup_remote_worktree` lives here rather than in `tddy-core`: it is `git clone` plus
`git worktree add` through the remote-shell port, parameterised by a session-id **string**. It
never reads a changeset. A target's checkout is `$HOME/.tddy/repos/<repository>/.worktrees/<session>`
on the target, with `$HOME` resolved through its shell.

## What stayed in `tddy-core`

`tddy_core::worktree` keeps the four functions that genuinely read a `Changeset` —
`setup_worktree_for_session`, `setup_worktree_for_session_with_integration_base`,
`setup_worktree_for_session_with_optional_chain_base` and
`resolve_persisted_worktree_integration_base_for_session` — and re-exports this crate with
`pub use tddy_git::*;`. `tddy_core::ssh_exec` is a facade over `tddy_git::ssh_exec`.

**No public path changed.** Every pre-existing `tddy_core::worktree::…` and `tddy_core::ssh_exec::…`
path still resolves, and no consumer was edited. Write new code against `tddy_git` directly.

## Error convention

Every fallible function returns `Result<_, String>`, carrying the `git` invocation's own stderr,
except `remote_checkout`, whose `RemoteCheckoutError` carries the target's own words per failure
kind. The `String` convention is the one the code arrived with and is deliberately unchanged — a
typed error would be a behaviour change to 35 dependents.
