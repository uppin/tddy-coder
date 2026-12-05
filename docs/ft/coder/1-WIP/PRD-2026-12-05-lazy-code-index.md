# Language servers start on first use - PRD

**Date**: 2026-12-05
**PRD Type**: Requirement Update

## Affected Features

- **Primary feature**: [Warm code-intelligence daemon](../warm-code-intelligence-daemon.md). Four changes:
  - No code index is loaded when a session starts.
  - A root's language servers start only for the languages the root holds.
  - The index daemon releases a language server that has gone unused.
  - `run-index-daemon` no longer warms its checkout unless asked.
- **Related feature**: [Session code pane § Indexing indicator](../../web/session-code-pane.md#indexing-indicator).
  The session header names a worktree whose index is not loaded, and the host no longer loads an index
  in the background at session start.
- **Related feature**: [Sessions drawer § Start progress](../../web/session-drawer.md#start-progress).
  A session start no longer loads the worktree's code index.

## Summary

A language server, and rust-analyzer above all, is started only when something first **uses** a
worktree's code index:
- the Code pane opens on the worktree,
- a code-navigation request is made against it,
- the session agent calls a code tool, or
- `tddy-tools restructure` sends its first request.

When one is started, it is the server for the language the code is written in: rust-analyzer for a
Rust workspace, an extension language's server for that language's files, and never rust-analyzer
for a tree that is not Rust. A server nobody has used for ten minutes is released, and the next use
starts it again.

## Background

On 2026-12-04/05 a Mac running Tddy Desktop ran out of memory and its daemon stalled for minutes at a
time. Two causes held about 35 GB of rust-analyzer on a 32 GB machine:
- The daemon started rust-analyzer for every new Rust session's worktree, whether or not anyone
  looked at its code. The logs show 23 warms over 19 worktrees in one day.
- Agents' `./run-index-daemon` instances each warmed their checkout as soon as they started and
  never let it go.

Inside the index daemon nothing releases a server once loaded. The process as a whole stops only
after 30 minutes with no traffic on **any** root, which a busy host never reaches. The investigation
is recorded in `docs/dev/todo/2026-12-05-daemon-instability-investigation.md` (PR #1153).

The requirement is that loading is lazy: the cost of a language server (minutes of CPU, gigabytes of
memory) is paid by the first use, never by a session start nobody follows up.

## Proposed Changes

### What's changing

1. **No load at session start.** A Claude CLI, Cursor CLI or workspace session whose worktree holds a
   Rust workspace is no longer warmed in the background when the worktree becomes ready. Starting a
   session starts no language server and no index daemon.
2. **First use loads, as today.** These start the index daemon if needed and load the worktree's
   index:
   - opening the session's Code pane;
   - a go-to-definition, references or hover request;
   - the session agent's first code tool (`Lsp*`, `restructure_*`);
   - `tddy-tools restructure` against `TDDY_INDEX_SOCKET`.
3. **The server for the code's language.** `Warm` and a restructure run start the servers for the
   languages the root holds:
   - **rust-analyzer** only when the root is a Rust workspace (`Cargo.toml` at its root);
   - an **extension language's server** only when the root holds files of that language.

   A root that holds no Rust workspace never starts rust-analyzer. A root holding both starts each
   server it needs.
4. **Idle servers are released.** The index daemon itself releases a root's language server once it
   has gone **10 minutes** without use, checking at least every minute.
   - The root then reads as not loaded to anyone watching it (`IDLE`).
   - The next use starts the server again.
   - An open Code pane keeps its root in use, as it does today.
5. **The session header names an unloaded index.** For a worktree that has an index (a Rust workspace,
   or a tree with an extension language) but holds no loaded server, the header shows a quiet
   *Index not loaded*. It changes to *Indexing — `<phase>` `<n>`%* when a first use starts the load,
   and disappears once the index is ready.
   - A watch that **ended** (no index daemon running, or it stopped) still shows nothing, as today.
   - The Code pane's strip is unchanged: the pane loads on open, so an unloaded root still reads
     *Code index starting…* there.
6. **`./run-index-daemon` starts without warming.**
   - The script starts or reuses its checkout's daemon and prints the `export` line. It no longer
     runs `tddy-tools restructure warm`.
   - `--warm` asks for the old behaviour.
   - `--no-warm` is still accepted, as the explicit spelling of the default.

### What's staying the same

- **The index daemon's own lifecycle.** It still starts on first need, is supervised, restarts after
  exiting, stops once wholly idle (`index_daemon.idle_timeout_secs`, default 30 min), and is cancelled
  on shutdown.
- **What `WatchRoot` / `WatchCodeIndex` do.** They are passive: watching starts nothing.
- **The Code pane.** It warms on open, keeps its root in use while open, and warms again a root
  released while it is open.
- **Navigation answers.** They still say whether the index had loaded.
- **The `Warm` RPC.** Its contract (progress, `ready` meaning the graph is loaded) is unchanged; only
  which server it starts changes.
- **`run-index-daemon --status` and `--stop`.**

## Impact Analysis

### Technical impact

- **`tddy-daemon-rpc`**: `code_index_warmup`'s session-start warm (`IndexWarmupObserver`,
  `warm_for_session*`) is removed. `drain_warm` stays for the Code pane.
- **`tddy-daemon`**: `install_session_host` no longer installs a worktree observer (wiring only).
- **`tddy-session-lifecycle`, `tddy-agent-launch`**: the `SessionWorktreeObserver` port exists only
  for that warm. It is removed with its builder, field and two `announce_worktree_ready` call sites.
- **`tddy-index-daemon`**:
  - A root's languages are read from its tree (Rust manifest, extension files).
  - `Warm` and `servers_for_a_run` start servers for those languages only.
  - The service reaps its registry's idle servers on a ticker no slower than the registry's idle limit.
- **`run-index-daemon`** (repo script) and its `#[ignore]` production tests: the default flips to no
  warm, and `--warm` is added.
- **`tddy-session-web`**: a new *not loaded* status, distinct from an ended watch, rendered by the
  header indicator.
- **Performance**:
  - Session starts no longer spawn a multi-gigabyte process.
  - The first use of a worktree pays its cold load (minutes on this workspace), as the Code pane and
    agents already did on worktrees nobody had warmed.

### User impact

- **Session header.** A new session's header says *Index not loaded* instead of showing indexing
  progress right after the start.
- **Code pane.** Opening it on a worktree not loaded since its start shows *Code index starting…*
  followed by indexing progress. Before, the load had often finished by the time the pane opened.
- **Agents running `restructure`.** The first request loads the graph unless they ran
  `./run-index-daemon --warm`.
- **Machine resources.** Memory and CPU are spent only on worktrees in use, and are given back
  10 minutes after their last use.

## Implementation Plan

1. **Index daemon:** read a root's languages; start only those servers from `Warm` and from a run;
   reap idle servers from the service.
2. **Session-start warm:** remove it and its observer port across `tddy-daemon-rpc`, `tddy-daemon`,
   `tddy-session-lifecycle` and `tddy-agent-launch`.
3. **Web:** the header's *not loaded* state.
4. **Script:** `run-index-daemon` defaults to no warm and gains `--warm`; agent-facing docs
   (code-restructuring skill, `CLAUDE.md`/`AGENTS.md`) follow.
5. **Testing:**
   - index-daemon acceptance tests over `fake_lsp` (language choice, reaping, re-start after a reap);
   - a Cypress component test for the header;
   - the script's production tests;
   - the session-start warm tests are removed.

## Acceptance Criteria

- [ ] Starting a session warms no code index and starts no language server or index daemon
  ([Warm code-intelligence daemon](../warm-code-intelligence-daemon.md)).
- [ ] Opening the Code pane, a navigation request, an agent code tool and `tddy-tools restructure`
  each still load the index on first use ([Session code pane](../../web/session-code-pane.md)).
- [ ] `Warm` of a root without `Cargo.toml` starts no rust-analyzer, and starts the server of an
  extension language whose files it holds.
- [ ] `Warm` of a Rust workspace starts rust-analyzer.
- [ ] A restructure run whose plan touches only an extension language's files starts no
  rust-analyzer.
- [ ] A root unused past the idle limit has its server released, its watchers read `IDLE`, and its
  next use starts the server again.
- [ ] The session header shows *Index not loaded* for an indexable worktree with no loaded server,
  and nothing for a watch that ended
  ([Indexing indicator](../../web/session-code-pane.md#indexing-indicator)).
- [ ] `./run-index-daemon` with no argument starts without warming, `--warm` warms, and `--no-warm`
  is still accepted.

## References

### Affected features (complete list)

- [Warm code-intelligence daemon](../warm-code-intelligence-daemon.md): on-demand loading, language
  choice, idle release, `run-index-daemon` default.
- [Session code pane § Indexing indicator](../../web/session-code-pane.md#indexing-indicator): the
  header's *not loaded* state; no background load at session start.
- [Sessions drawer § Start progress](../../web/session-drawer.md#start-progress): a start no longer
  loads the code index.

### Related documentation

- Investigation: `docs/dev/todo/2026-12-05-daemon-instability-investigation.md` (PR #1153).
- Changeset: [`docs/dev/1-WIP/2026-12-05-lazy-code-index.md`](../../../dev/1-WIP/2026-12-05-lazy-code-index.md).
