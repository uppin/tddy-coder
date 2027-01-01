# tddy-git architecture

## Overview

Pure `git` plumbing. Every function shells out to the `git` command line (or to `ssh` for the
remote-host variant) and returns `Result<_, String>` carrying the command's own stderr. Nothing here
knows what a session, changeset or workflow is — the session-aware layer built on top of it is
[`tddy_session_worktree::worktree`](../../tddy-session-worktree/docs/architecture.md), which takes
this crate's operations through the port below and does not re-export it.

All modules are private and glob re-exported at the root, so every item is `tddy_git::<item>`
regardless of which module holds it.

## Modules

### The port (`contract/`, `api/`, `testing/`, `plumbing.rs`)

The `GitPlumbing` trait and the two values it names (`GitRemoteSshEnv`, `WorktreeInfo`) live in the
contract `tddy-git/contract`; the crate's interface (`tddy-git/api`) offers them to callers, who
take `dyn GitPlumbing` and have the wiring fill it. The contract holds the pure rules that
spawn no `git` (ref-name derivation and validation, slugs), which the interface re-exports beside
its own `.worktrees/` path rules.
`GitCli`, a unit struct in `plumbing.rs`, implements the port over the free functions below; no
state moves. `tddy-git/testing` holds `NoGitPlumbing`, a double that panics on every call, for
suites whose workflows never reach git; it names the contract only, as a library for tests must.

Two ports stand beside `GitPlumbing`: `UserShellGit` (git and path probes run through the shell of
another OS user) and `TargetCheckouts` (a session's checkout on a target). `HostGit` is the three as
one object, which the daemon installs on its session host; `GitCli` implements it. `RepoGit`, also
in `testing/`, runs `git` against a suite's own repository and panics on what it does not cover.

### Refs (`contract/src/refs.rs`) — branch and ref names

Pure string rules; no `git` probe unless stated.

- **local_branch_name_for_remote(reference, remote) -> &str**: Strips one leading `<remote>/`. The
  legacy **local_branch_name** strips `origin/`. Branch pickers deal in remote-tracking names; a
  worktree must be put on the local one.
- **validate_integration_base_ref**: Accepts any `<remote>/<single-branch-segment>` ref (the remote
  is not required to be `origin`); rejects empty, multi-segment paths, whitespace, and characters
  that could widen a `git` invocation beyond a single branch argument.
- **validate_chain_pr_integration_base_ref**: Accepts `<remote>/<path>` where `path` may contain `/`
  (multi-segment); rejects `..`, `--`, empty segments, whitespace, and shell-oriented metacharacters
  in the path. The remote is not required to be `origin`.
- **slugify_for_branch**: The branch-safe slug used to derive `feature/<slug>` from a session name.
- **first_free_suffixed_branch_name(repo_root, branch)**: The first `<branch>-<n>` (`n` from 1) no
  local branch holds — the name **create_worktree_with_retry**'s suffixing loop would land on,
  computed **without creating** a branch or worktree. Backs the `suggested_branch_name` a refused
  session creation reports (see
  [session-branch-conflict.md](../../../docs/ft/daemon/session-branch-conflict.md)); a repo whose
  refs cannot be listed reports nothing as taken and so suggests `<branch>-1`.

### Rev (`rev.rs`) — `git rev-parse` wrappers

- **checked_out_branch_name(worktree_dir) -> Option<String>**: The branch a worktree actually has
  checked out, or `None` on a detached `HEAD`. **find_existing_worktree_for_branch_ref** may answer
  with a worktree that merely *shares* a branch's tip commit, which is fine for a caller that only
  displays an indicator and wrong for one about to write — a mutation asks this first and refuses on
  a mismatch.
- `git_rev_parse`, `git_rev_parse_abbrev_ref`, `git_head_branch_name` are crate-internal, shared with
  the worktree lookups.

### Remote (`remote.rs`) — fetch, push and remote resolution

- **set_git_ssh_command**: Sets, once, the `GIT_SSH_COMMAND` applied to every `git` subprocess that
  contacts a remote. Set at daemon startup from `DaemonConfig::git.ssh_command`; `None` (the default)
  inherits the ambient environment. Both paths run through `batch_mode_ssh_command`, so an
  unsettled ambient ssh still gets `BatchMode=yes` and can never open a terminal prompt.
- **set_git_network_timeout / git_network_timeout / DEFAULT_GIT_NETWORK_TIMEOUT**: The bound the
  runner below applies, in seconds (`u64`, default **300**). Set once at daemon and desktop
  startup from `DaemonConfig::git.network_timeout_secs` (`network_timeout()`, clamped to at least
  1); unset means 300 s.
- **FALLBACK_DEFAULT_INTEGRATION_BASE_REF**: `origin/master` — the last-resort default ref used when
  no remote can be detected (used by **fetch_origin_master**). Project registry rows without
  `main_branch_ref` are resolved **live** by the daemon via
  **resolve_default_integration_base_ref_with_remote**, not this constant.
- **detect_default_remote_name(repo_root) -> Option<String>**: Runs
  `git rev-parse --abbrev-ref @{upstream}` and returns the segment before the first `/` as the
  tracked remote. `None` on a detached `HEAD`, a branch with no upstream, or any `git` error — the
  probe never errors the caller.
- **resolve_default_integration_base_ref_with_remote(repo_root, preferred_remote)**: Chooses
  `preferred_remote` → **detect_default_remote_name** → `origin` (last resort), runs
  `git fetch <remote>`, then prefers `<remote>/master` if present, else `<remote>/main`, else follows
  `refs/remotes/<remote>/HEAD` when it resolves to a valid `<remote>/<branch>`. The bare
  **resolve_default_integration_base_ref** delegates with `None`.
- **fetch_integration_base**: Splits the validated ref on the first `/` into `(remote, branch)` and
  runs `git fetch <remote> <branch>` (single-segment). **fetch_origin_master** is the same with
  **FALLBACK_DEFAULT_INTEGRATION_BASE_REF**.
- **fetch_chain_pr_integration_base**: Validates with **validate_chain_pr_integration_base_ref**,
  splits on the first `/` into `(remote, path)`, then runs `git fetch <remote> <path>`.
- **fetch_selected_branch_before_checkout(repo_root, integration_base_ref, branch)**: Fetches the
  branch a work-on-selected-branch start is about to check out, from the remote of the given
  integration base ref. The fetch always runs — it picks up a branch pushed from another host,
  refreshes a stale tracking ref, and a successful fetch opportunistically creates
  `refs/remotes/<remote>/<branch>` so `git worktree add <path> <branch>` can create the local
  tracking branch. A failed fetch (offline host, deleted branch) is survived only when the branch
  already resolves locally (`refs/heads/<branch>` or the tracking ref); when it does not, the error
  names the branch, the remote and the failed fetch. No fallback to creating a branch.
- **push_new_branch_to_remote(worktree_dir, branch, remote)**: Runs `git push -u <remote> <branch>`.
  The legacy **push_new_branch_to_origin** wraps it with `"origin"`.
- **remote_branch_ref_sha(repo_root, branch)**: `git rev-parse --verify --quiet
  refs/remotes/<remote>/<branch>` against the detected default remote (else `origin`); `None` when
  the ref is absent or `git` fails.
- **list_recent_remote_branches / list_recent_remote_branches_skip**: Take a `remote` and list lines
  starting with `<remote>/`, skipping `<remote>/HEAD`.

### Bounded runner (`remote_process.rs`) — every remote operation's bound, session and ssh

Every fetch, push and base-ref resolution above runs through **run_bounded_remote_git** with a
`GitRemoteSshEnv` (settled or ambient). One runner owns spawn → bounded wait → kill: the child
starts in **its own session** (`setsid`, so no controlling terminal), stdin is null,
`GIT_TERMINAL_PROMPT=0` is set, ssh always carries `BatchMode=yes`, stdout/stderr drain on reader
threads, and a waiter thread with a deadline kills the **process group** (`kill(-pid, SIGKILL)`)
on expiry, then reaps the child. The failure names the bound:
`git fetch origin: no answer within 300 s — killed`. **remote_git_command** builds the
`Command` the runner spawns and never runs one itself. Every function here that runs git takes a `GitProgram`
(`tddy-git-exec-contract`) as its first argument: the caller resolves it, so `TDDY_GIT_BIN` applies where the caller
resolves it.

### Worktree (`worktree.rs`) — linked worktrees

Worktrees live in `.worktrees/` relative to the repository root (**worktree_dir**).

- **create_worktree_on**: (every function in this list that touches disk takes the filesystem port,
  `tddy_fs_contract::Fs`, from its caller.) Creates a worktree with an optional `start_point` (a remote-tracking ref);
  without one it branches from `HEAD`. When the target path already exists as a linked worktree of
  this repository whose `HEAD` matches the branch, it is **reused** rather than re-added — the case of
  a changeset that lost its `worktree` field while the directory stayed registered with `git`.
- **create_worktree_with_retry**: **create_worktree_on**, retrying with `-1`, `-2`, … when the branch
  already exists. Returns `(worktree_path, actual_branch_name)`.
- **add_worktree_for_existing_branch_on**: Adds a linked worktree at `.worktrees/<name>` on an
  **existing** local branch. When `git` refuses because the branch is checked out elsewhere (the
  primary checkout on `main`, typically), it adds a detached worktree at the branch tip and then
  `git switch --ignore-other-worktrees <branch>` inside it.
- **find_existing_worktree_for_branch_ref**: Finds a worktree to reuse for a branch ref, in two
  tiers: (1) a registered worktree whose current branch equals the ref's abbreviated name; (2) else a
  worktree **under `.worktrees/`** whose `HEAD` equals the ref's resolved commit — which covers
  `origin/feature/x` against a local `feature/x`. **try_find_existing_worktree_for_branch_ref** is the
  same but returns `Ok(None)` when the ref does not resolve yet; **worktree_path_for_branch** is the
  non-erroring display wrapper, collapsing every error to `None`.
- Tier 1 spans **every** registered worktree, wherever it lives — a worktree outside `.worktrees/`
  that `git worktree list` reports is found by branch name. Tier 2, the tip-commit match, looks only
  under `.worktrees/`. Neither tier ever returns a **home checkout**
  (**is_home_checkout**: `.worktrees/<project>/homes/<session_id>`, or the legacy shared
  `<project>/home`): a home belongs to the project-home or orchestrator session it was cut for, so a
  start asked to work on a branch is never placed in another session's read-only home.
  **home_checkout_session_id** reads the session id a `homes/` path names, for the refusal the start
  paths answer with when a request adopts a home checkout as its `repo_path`.
- **remove_worktree_on**: `git worktree remove --force`.
- **list_worktrees**: The main worktree and every linked one, as **WorktreeInfo**.

### Remote checkout (`remote_checkout.rs`, `ssh_exec.rs`)

- **remote_checkout_root(shell, git_url)**: Reads the target user's home through the
  `tddy_remote_shell::RemoteShell` port the caller supplies (`printf '%s' "$HOME"`) and returns
  `<home>/.tddy/repos/<repository>`, where `<repository>` is the name the git URL's last segment
  names without `.git` (**repository_name_of**; `repo` for a URL naming no segment).
- **setup_remote_worktree(shell, &RemoteWorktreeRequest)**: Clones (or, for a project with no
  URL, initialises) the repository at that root when it is absent, fetches, then adds
  `.worktrees/<session_id>` on the requested branch — `RemoteBranch::NewFrom { name, base_ref }`
  cuts `name` from `base_ref`, `RemoteBranch::Existing { name }` checks `name` out — and returns
  `RemoteCheckout { root, worktree, branch }`. A `NewFrom` with `base_ref: None` is cut from the
  clone's own default integration base, probed on the target after the fetch in one call: the
  first of `DEFAULT_BASE_REFS` (`origin/master`, `origin/main`, `origin/HEAD`) the clone holds,
  printed between sentinels — never the clone's `HEAD`, which nothing moves after the clone. A
  project with no URL (no remote on its clone) is cut from its `HEAD`. Idempotent: a worktree already
  at that path is left alone. Failures are `RemoteCheckoutError` (`HomeUnresolved`,
  `Clone { url, stderr }`, `Fetch`, `Worktree`, `NoDefaultBase { root }`, `Shell`), carrying the
  target's own words. The session id is only a
  string; nothing here reads a changeset.
- **Clone and fetch on the target** run under **`REMOTE_GIT_TRANSFER_DEADLINE`** (4 h), not the
  shell's 60 s `DEFAULT_EXEC_DEADLINE`: how long a first clone takes depends on the repository's size
  and the target's link. Both run as `GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git …`, because
  `coder ssh` always allocates a pty — without them a missing credential waits on a prompt nobody
  answers until the deadline; with them it fails at once with git's own words (`Clone`/`Fetch`).
  The home probe, `test -d`, the base probe and `git worktree add` keep the default deadline.
  **remote_worktree_setup_budget(start_budget)** is the least a caller may wrap the whole setup in:
  `max(start_budget, REMOTE_GIT_TRANSFER_DEADLINE)`, so no outer bound cuts the transfer short.
- **ssh_exec**: `shell_single_quote`. This crate spawns no `ssh` of its
  own; there is no fallback to the local filesystem when the remote command fails.

## The home worktree (`home_worktree.rs`)

A project's [project-home session](../../../docs/ft/daemon/project-concept.md#project-home-session)
runs in its own dedicated checkout, detached at the project's trunk — not a per-session branch
worktree, and no longer one checkout shared by every home session of the project:

- `session_home_worktree_path(worktrees_root, project_id, session_id)` →
  `<worktrees_root>/<project_id>/homes/<session_id>`, the worktree a project-home or orchestrator
  session works in, cut for it alone
  (`session_home_worktrees_root` names the `<project_id>/homes` area).
- `ensure_session_home_worktree(main_repo, worktrees_root, project_id, session_id, main_branch_ref)`
  creates it detached at the fetched ref when absent and returns it untouched when present — it is
  that session's alone, so whatever state it is in is the session's own to refresh.
- `home_worktree_path(worktrees_root, project_id)` → `<worktrees_root>/<project_id>/home`, the
  **legacy shared** home sessions were placed on before each had its own. Nothing creates it any
  more; a resumed session still recording it migrates to its own (in `tddy-agent-launch`), and
  `DeleteWorktree` refuses it like every other home worktree.
- `ensure_home_worktree_on(fs, main_repo, worktrees_root, project_id, main_branch_ref)` returns it when it
  is already one of `main_repo`'s linked worktrees (`git worktree list --porcelain`, compared
  canonicalized); otherwise fetches the ref, checks it resolves to a commit, and runs
  `git worktree add --detach <path> <ref>`. A path there that is not that worktree is
  `HomeWorktreeError::PathTaken`; an unresolvable ref is `UnknownRef`; any failing git command is
  `Git` with git's stderr.
- `fast_forward_home_worktree(home, main_branch_ref)` fetches and `git merge --ff-only`s — the home
  worktree has no commits of its own, so anything but a fast-forward is an error, never a reset.
- A ref is fetched only when its first segment names one of the repository's remotes
  (`origin/main` → `git fetch origin main`); a local branch has nothing to fetch.

## Base freshness (`base_freshness.rs`)

An orchestrator checks its home worktree against its project's trunk by tool, rather than relying on
the fast-forward a start or resume runs. Nothing here runs on a timer.

- `base_freshness(home, trunk_ref)` fetches the trunk ref's branch, then reports a `BaseFreshness`:
  `trunk_ref`, `home_commit`, `remote_tip`, `ahead`, `behind` and `fetched_at_unix_ms`. `behind`
  counts what landed on the remote since the home's commit, not since the last fetch.
- `refresh_home(home, trunk_ref)` fetches and fast-forwards the home to the tip, answering where it
  then stands. A home with commits of its own is `RefreshRefusal::Diverged` (carrying where it
  stands) and is left untouched; a failing git command is `RefreshRefusal::Git`.
- `CutBase { commit, behind }` is the commit a session's worktree was cut from and how many commits
  its upstream has that it does not. `CutBase::of_worktree` reads it; a branch with no upstream has
  no remote tip to be behind and reads zero, while an unreadable `HEAD` or count is an error.
  `CUT_BASE_COMMIT_ARGS` and `CUT_BASE_BEHIND_ARGS` are the git invocations, shared by the local cut
  (run here) and the remote cut (run through the target's shell). `branch_of_worktree` reads the
  branch checked out.

A session host reaches these through `GitPlumbing` (`ensure_session_home_worktree`, which takes a
`HomeWorktreeCut`, `fast_forward_home_worktree`, `cut_base`, `branch_of_worktree`, `base_freshness` and
`refresh_home`), which `GitCli` implements. The values and the three path functions are in
`tddy-git/contract`, offered again by `tddy-git/api`.
