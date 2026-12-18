# Changeset: Environment and Explicit Session-File Resolution in tddy-tools

**Date**: 2026-12-15
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — three crates (`tddy-agent-backend`, `tddy-tools`, `tddy-tools-cli`), binary acceptance tests over real MCP stdio and CLI
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-env-session-source-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Own `tddy-tools`'s session-source precedence and explicit `--session-file` support:
- `tddy_agent_backend::session_pointer::{SESSION_POINTER_FILENAME, read_session_pointer, read_session_pointer_on}` — read a single explicit pointer file without directory walking.
- `tddy_tools::session_source::{resolve_session_with_file, resolve_current_session_with_file}` — resolve in order `--socket` → `--session-file` → environment (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, trimmed non-empty) → legacy pointer walk.
- `tddy-tools-cli` global `--session-file <PATH>` flag passed into `resolve_current_session_with_file`.

## Boundaries

- Does **not** remove `<repo>/.tddy/session.json` writers or delete `find_session_pointer` yet — that migration belongs to `n4` (`feature/session-isolation/home-session-pointer`, queue `n108`) so this PR is independently mergeable while existing launchers still write `.tddy/session.json`.
- Does **not** implement daemon startup sweeping of stale pointers (`n2`, `feature/session-isolation/sweep-dead-pointers`, queue `n109`).
- Does **not** change startup refusal logging to `TDDY_TOOLS_LOG_FILE` (`n3`, `feature/session-isolation/log-startup-refusal`, queue `n110`) — note both `n1` and standalone `n3` touch different regions of `packages/tddy-tools-cli/src/main.rs` (`Args` + resolution call here vs logging/refusal helper in `n3`).

## Placement

**Streak:** `#session-isolation` — n1 of 5 (queue item `n107`)
**PR:** [#1242](https://github.com/uppin/tddy-coder/pull/1242)
**Unit:** stack `env-session-source` — position 1 of 4 (**n1** · n2 · n4 · n5)
**Base:** `master`
**Snapshot mode:** full — modifies Rust crates (`tddy-agent-backend`, `tddy-tools`, `tddy-tools-cli`)
**Why stacked:** Root of stack `env-session-source`; `n4` (`n108`) consumes `--session-file` and `read_session_pointer`, `n2` (`n109`) consumes `SESSION_POINTER_FILENAME`, and `n5` (`n111`) exercises env-first resolution end to end.

## Dependencies

None — stack root based on `master`.

## Draft PR contract

First push (commit 2 of this PR, before `/green` implements the bodies):
- Published surface:
  - `tddy_agent_backend::session_pointer::SESSION_POINTER_FILENAME` (`"session.json"`), `read_session_pointer(path: &Path) -> Result<Option<SessionPointer>, SessionPointerError>`, `read_session_pointer_on(fs: &dyn tddy_fs::Fs, path: &Path) -> Result<Option<SessionPointer>, SessionPointerError>` (stubbed `// TODO(n1): implement`).
  - `tddy_tools::session_source::{resolve_session_with_file, resolve_current_session_with_file}` (stubbed `// TODO(n1): implement`).
  - `Args.session_file: Option<PathBuf>` (`--session-file`) in `packages/tddy-tools-cli/src/main.rs` wired to `resolve_current_session_with_file`.
- Failing acceptance and unit tests specifying env-first resolution, `--session-file` direct read + liveness checks, and no foreign pointer adoption on MCP/CLI startup.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — depends on no other node in the streak
**Concurrent with:** n2 (`feature/session-isolation/sweep-dead-pointers`), n3 (`feature/session-isolation/log-startup-refusal`)
**Blocks:** n4 (`feature/session-isolation/home-session-pointer`), n5 (`feature/session-isolation/cross-session-isolation`)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5      n1 → n2      n2 ⇒ n5      n4 ⇒ n5      (n3: standalone)

## Affected Packages

- **tddy-agent-backend**: [README.md](../../../packages/tddy-agent-backend/README.md), [architecture.md](../../../packages/tddy-agent-backend/docs/architecture.md) — add `SESSION_POINTER_FILENAME`, `read_session_pointer`, `read_session_pointer_on`
- **tddy-tools**: [README.md](../../../packages/tddy-tools/README.md), [session-resolution.md](../../../packages/tddy-tools/docs/session-resolution.md) — update `session_source` precedence and add explicit session-file resolution
- **tddy-tools-cli**: [README.md](../../../packages/tddy-tools-cli/README.md) — add `--session-file` flag and binary acceptance tests (`tddy-tools-cli` has no `docs/code-issues/` directory; not analyzed)

## Related Feature Documentation

- [PRD-2026-12-15-env-session-source.md](../../ft/daemon/1-WIP/PRD-2026-12-15-env-session-source.md)

## Summary

Make `tddy-tools` honor an explicit `--session-file` or a session already named in its environment (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SOCKET`, `TDDY_SESSION_ID`) before touching any `.tddy/session.json` pointer file on disk.

## Background

When Tddy Desktop relaunched after a hard stop, a project-home session's `tddy-tools --mcp` server — which already had its full `TDDY_REMOTE_*` identity in `claude-mcp-config.json` — walked up from its worktree, found a parent checkout's stale `.tddy/session.json`, and exited 1 before the MCP handshake. When the parent pointer was live, `adopt_session` silently adopted that other session's `TDDY_REPO_DIR` and `notify` credentials. Furthermore, migrating session pointers out of repositories into `<tddy_home>` via a per-session `PATH` wrapper (`n4`) requires `tddy-tools --session-file <path>`.

## Scope

- [ ] **Package Documentation**: Update `tddy-agent-backend`, `tddy-tools`, and `tddy-tools-cli` docs on wrap
- [ ] **Implementation**: Add `read_session_pointer{,_on}` + `SESSION_POINTER_FILENAME`, update `session_source` precedence, wire `--session-file` in `tddy-tools-cli`
- [ ] **Testing**: All acceptance and unit tests passing across `tddy-agent-backend`, `tddy-tools`, and `tddy-tools-cli`
- [ ] **Integration**: Real `tddy-tools --mcp` stdio handshake and CLI `--session-file` verified
- [ ] **Technical Debt**: Production readiness gaps addressed
- [ ] **Code Quality**: Scoped clippy and rustfmt clean

## Technical Changes

### State A (Current)

- `tddy_agent_backend::session_pointer` exposes only `find_session_pointer` / `find_session_pointer_on`, which walks `start.ancestors()` to `/`.
- `tddy_tools::session_source::resolve_session(explicit_socket, cwd, env)` checks: (1) `--socket`, (2) `find_session_pointer(cwd)`, (3) `TDDY_SOCKET`. It ignores `TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, and `TDDY_SESSION_ID`, and runs the pointer walk before checking the environment.
- `tddy-tools-cli/src/main.rs` accepts only `--socket` and calls `resolve_current_session(args.socket.as_deref())`.

### State B (Target)

- `tddy_agent_backend::session_pointer` defines `SESSION_POINTER_FILENAME = "session.json"` and `read_session_pointer` / `read_session_pointer_on` reading one exact file through `tddy_fs::Fs` (`Ok(None)` on `NotFound`, `Err(SessionPointerError)` on I/O or JSON parse error).
- `tddy_tools::session_source` defines `resolve_session_with_file(explicit_socket, explicit_session_file, cwd, env)` and `resolve_current_session_with_file(explicit_socket, explicit_session_file)` (with `resolve_session` / `resolve_current_session` delegating with `None`):
  1. `explicit_socket` (`--socket`) → `SessionSource::Arg`
  2. `explicit_session_file` (`--session-file`) → reads that exact path via `read_session_pointer`; missing file is `UnreadablePointer { path, cause: Invalid(...) }`, invalid JSON / `OwnerGone` / `SocketMissing` is `UnreadablePointer`; valid pointer returns `SessionSource::PointerFile(path)`
  3. Environment (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, or `TDDY_SOCKET` non-empty after trimming) → returns `SessionSource::Env` immediately without touching the filesystem; populates `socket` from `TDDY_SOCKET` and `session_dir` from `TDDY_SESSION_DIR` if non-empty, leaving `repo_dir: None`, `remote: empty`, `notify: empty` so `adopt_session` never injects foreign pointer values
  4. Legacy `find_session_pointer(cwd)` walk when none of 1–3 is set (removed by `n4`)
- `tddy-tools-cli/src/main.rs` adds `--session-file <PATH>` (`global = true`) and calls `resolve_current_session_with_file(args.socket.as_deref(), args.session_file.as_deref())`.

### Delta (What's Changing)

#### tddy-agent-backend
- **API**: Add `pub const SESSION_POINTER_FILENAME: &str = "session.json"`, `pub fn read_session_pointer`, `pub fn read_session_pointer_on` in `src/session_pointer.rs`.

#### tddy-tools
- **API**: Add `resolve_session_with_file`, `resolve_current_session_with_file` in `src/session_source.rs`.
- **Implementation**: Check `--socket`, then `--session-file`, then non-empty session env vars, then legacy walk.
- **Tests**: Update existing pointer-vs-env tests in `tests/session_source_unit.rs` to reflect env-first precedence and add unit tests for `TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, whitespace-only env, and `--session-file` happy/error paths.

#### tddy-tools-cli
- **CLI**: Add `#[arg(long, global = true)] session_file: Option<std::path::PathBuf>` to `Args` in `src/main.rs` and call `resolve_current_session_with_file`.
- **Tests**: Add `tests/session_source_env.rs` running the real `tddy-tools` binary for `--mcp` and CLI `--session-file`.

## Green Steps

1. Implement `read_session_pointer_on` and `read_session_pointer` in `packages/tddy-agent-backend/src/session_pointer.rs` using `tddy_fs::Fs::read_to_string` (returning `Ok(None)` on `NotFound`, `Err(SessionPointerError)` on other I/O or JSON errors).
2. Implement `resolve_session_with_file` and `resolve_current_session_with_file` in `packages/tddy-tools/src/session_source.rs` with precedence `--socket` → `--session-file` → env (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, trimmed non-empty) → legacy `find_session_pointer`, and have `resolve_session` / `resolve_current_session` delegate to them.
3. Update the three legacy pointer-beats-`TDDY_SOCKET` tests in `packages/tddy-tools/tests/session_source_unit.rs` (`the_pointer_above_the_cwd_wins_over_the_environment` → env beats pointer; corrupt and dead-owner pointer tests pass empty env to verify refusal is still fatal when relying on the pointer).
4. Wire `args.session_file.as_deref()` into `resolve_current_session_with_file` in `packages/tddy-tools-cli/src/main.rs`.
5. Run `./test -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli` and `cargo clippy -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli -- -D warnings` + `cargo fmt --all --check`.

## Implementation Milestones

- [ ] `read_session_pointer{,_on}` passing unit tests in `tddy-agent-backend`
- [ ] `resolve_session_with_file` env-first & `--session-file` passing unit tests in `tddy-tools`
- [ ] Real binary `--mcp` and `--session-file` acceptance tests passing in `tddy-tools-cli`

## Testing Plan

### Testing Strategy
- **Primary Test Level**: Integration / Binary acceptance tests in `tddy-tools-cli/tests/session_source_env.rs` exercising the compiled `tddy-tools` binary over real MCP stdio and CLI invocations, paired with fast unit tests in `tddy-tools/tests/session_source_unit.rs` and `tddy-agent-backend/tests/session_pointer.rs`.
- **Why**: Startup resolution runs inside `tddy-tools-cli/src/main.rs` before `run_mcp_server()` or any subcommand; testing the real binary proves the MCP handshake succeeds and foreign `TDDY_REPO_DIR` is never adopted.

### Coverage Requirements
- [ ] Happy path: `TDDY_REMOTE_*` MCP server completes `initialize` over stdio despite dead-owner ancestor pointer
- [ ] Security isolation: `TDDY_REMOTE_*` MCP server does not adopt a live ancestor pointer's `TDDY_REPO_DIR`
- [ ] Explicit `--session-file`: CLI `submit` adopts the named file without walking cwd; missing/corrupt/dead-owner `--session-file` exits 1 naming the file
- [ ] Edge cases: whitespace-only env var is treated as unset; all five env var families (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`) skip the pointer walk

## Acceptance Tests

### tddy-tools-cli
- [ ] **Integration**: `mcp_server_with_remote_env_starts_despite_a_dead_owner_pointer_above_cwd` (`packages/tddy-tools-cli/tests/session_source_env.rs`)
- [ ] **Integration**: `mcp_server_with_remote_env_does_not_adopt_a_live_ancestor_pointers_repo_dir` (`packages/tddy-tools-cli/tests/session_source_env.rs`)
- [ ] **Integration**: `cli_with_explicit_session_file_reaches_the_named_session_and_refuses_a_missing_file` (`packages/tddy-tools-cli/tests/session_source_env.rs`)

### tddy-tools
- [ ] **Unit**: `resolve_session_with_file` env-first precedence, whitespace-only env, and `--session-file` valid/missing/dead-owner cases (`packages/tddy-tools/tests/session_source_unit.rs`)

### tddy-agent-backend
- [ ] **Unit**: `read_session_pointer_on` reads valid file, returns `None` on missing file, errors on invalid JSON (`packages/tddy-agent-backend/tests/session_pointer.rs`)

## Technical Debt & Production Readiness

*(Populated during development.)*

## Decisions & Trade-offs

- **All session-naming env vars beat the pointer (including `TDDY_SOCKET`)**: Agents never inherit `TDDY_*` (`agent_child_env` strips all inherited `TDDY_*`), so any session env var present was injected intentionally for `tddy-tools`. This protects managed-workflow MCP servers that set `TDDY_SOCKET` without `TDDY_REMOTE_*` and eliminates the test footgun where running `tddy-tools` with `TDDY_SOCKET` inside a worktree adopted the outer session's pointer.
- **Legacy upward walk kept temporarily**: Retained as fallback #4 in this PR so `n1` is independently mergeable before `n4` (`n108`) migrates all four launchers to `<tddy_home>` + per-session `bin/tddy-tools` wrappers and removes the upward walk.

## Refactoring Needed

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

*(Populated during validation.)*

## References

- [PRD-2026-12-15-env-session-source.md](../../ft/daemon/1-WIP/PRD-2026-12-15-env-session-source.md)
- [2026-11-07-session-pointer-ownership.md](../changesets/2026-11-07-session-pointer-ownership.md)

## TODO

- [x] Record initial discovery (`2026-12-15-env-session-source-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (auto-approved by operator)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-agent-backend -p tddy-tools -p tddy-tools-cli -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
