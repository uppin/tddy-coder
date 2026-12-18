# Changeset: Log tddy-tools Startup Refusal Reasons to TDDY_TOOLS_LOG_FILE

**Date**: 2026-12-15
**PR**: #1245
**Status**: 🚧 In Progress
**Type**: Enhancement
**Complexity**: 2 — single crate (`tddy-tools-cli`), small helper + binary acceptance tests
**Snapshot mode:** full

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-15-log-startup-refusal-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Own startup-refusal logging in `tddy-tools-cli` (`packages/tddy-tools-cli/src/main.rs`):
- Dedicated `LogDestination` / `report_startup_refusal` helper so every startup failure (unreadable/stale pointer, invalid CLI args, missing subcommand, `run_mcp_server()` / `run()` errors) writes its exact reason to `TDDY_TOOLS_LOG_FILE` via `log::error!` before exiting while keeping stderr non-duplicated.

## Boundaries

- Does **not** change `tddy-tools::session_source` precedence or add `--session-file` (`n1`, `feature/session-isolation/env-session-source`, queue `n107`). Note: both `n1` and this standalone PR edit different regions of `packages/tddy-tools-cli/src/main.rs` (`Args` + resolution call in `n1` vs `init_logging` + refusal helper here).
- Does **not** touch session-pointer writers (`n4`) or daemon startup sweeps (`n2`, `n5`).

## Placement

**Streak:** `#session-isolation` — n3 of 5 (queue item `n110`)
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — modifies Rust binary crate `tddy-tools-cli`
**Why standalone:** Depends on no other node in the streak, and no node in the streak (`n5` / `n111` included) depends on it.

## Dependencies

None — standalone PR based on `master`.

## Draft PR contract

First push (commit 2 of this PR, before `/green` implements the bodies):
- Published surface in `packages/tddy-tools-cli/src/main.rs`:
  - `enum LogDestination { File, Stderr }` returned by `init_logging() -> LogDestination`
  - `fn report_startup_refusal(destination: LogDestination, message: &str)` (stubbed `// TODO(n3): implement`)
- Failing binary acceptance tests in `packages/tddy-tools-cli/tests/startup_refusal_logging.rs`.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — standalone PR with zero dependencies
**Concurrent with:** n1 (`feature/session-isolation/env-session-source`), n2 (`feature/session-isolation/sweep-dead-pointers`)
**Blocks:** none

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5      n1 → n2      n2 ⇒ n5      n4 ⇒ n5      (n3: standalone)

## Affected Packages

- **tddy-tools-cli**: [README.md](../../../packages/tddy-tools-cli/README.md) — startup refusal logging helper in `src/main.rs` (`tddy-tools-cli` has no `docs/code-issues/` directory; not analyzed)

## Related Feature Documentation

- [PRD-2026-12-15-log-startup-refusal.md](../../ft/daemon/1-WIP/PRD-2026-12-15-log-startup-refusal.md)

## Summary

Route every `tddy-tools` startup refusal through a helper in `tddy-tools-cli/src/main.rs` so `TDDY_TOOLS_LOG_FILE` always records why the binary refused to start before exiting.

## Background

When `tddy-tools --mcp` exited 1 at startup due to an unreadable pointer or malformed `TDDY_SUBAGENTS_JSON`, `tddy-tools.mcp.log` remained silent because `main()` printed only to stderr (`eprintln!` / `?`) without logging via `log::error!`.

## Scope

- [ ] **Package Documentation**: Update `tddy-tools-cli` docs on wrap
- [ ] **Implementation**: Add `LogDestination` and `report_startup_refusal` helper in `packages/tddy-tools-cli/src/main.rs` and route all startup refusal exits through it
- [ ] **Testing**: All binary acceptance tests in `packages/tddy-tools-cli/tests/startup_refusal_logging.rs` passing alongside existing `tddy-tools-cli` suites
- [ ] **Technical Debt**: Production readiness gaps addressed
- [ ] **Code Quality**: Scoped clippy and rustfmt clean

## Technical Changes

### State A (Current)

- `init_logging()` returns `()`.
- `main()` calls `Args::parse()` (exits 2 directly on error without logging), calls `eprintln!("tddy-tools: {unreadable}"); std::process::exit(1);` on unreadable pointer without `log::error!`, and returns `Result<()>` from `block_on(run(args))` without logging `Err` to `TDDY_TOOLS_LOG_FILE`.

### State B (Target)

- `init_logging() -> LogDestination` returns `LogDestination::File` when `TDDY_TOOLS_LOG_FILE` opened successfully, `LogDestination::Stderr` otherwise.
- `report_startup_refusal(destination: LogDestination, message: &str)`:
  - When `LogDestination::File`: logs `log::error!(target: "tddy_tools::startup", "{message}")` (flushing immediately via `LogFile`'s per-record `tddy_fs::Fs::append`) AND writes `eprintln!("{message}")` so both the log file and stderr carry the exact reason.
  - When `LogDestination::Stderr`: writes `eprintln!("{message}")` once (avoiding duplicate stderr lines).
- `main()` uses `Args::try_parse()`: on `Err(err)` where `err.use_stderr()`, calls `report_startup_refusal(log_dest, &format!("tddy-tools: {err}"))` and exits with `err.exit_code()`; when `!err.use_stderr()` (`--help`, `--version`), calls `err.exit()` cleanly without logging an error.
- Unreadable pointer, missing subcommand (`None` → exit 2), runtime build error, and `run(args)` `Err(err)` all call `report_startup_refusal` before exiting with their original exit codes (`1` / `2`).

### Delta (What's Changing)

#### tddy-tools-cli
- **Implementation**: Update `init_logging` and `main` in `src/main.rs` with `LogDestination` and `report_startup_refusal`.
- **Tests**: Add `tests/startup_refusal_logging.rs`.

## Green Steps

1. Change `init_logging()` in `packages/tddy-tools-cli/src/main.rs` to return `LogDestination::File` when `LogFile::open` succeeds and `LogDestination::Stderr` otherwise.
2. Implement `report_startup_refusal(destination, message)` to emit `log::error!(target: "tddy_tools::startup", "{message}")` when `destination == LogDestination::File` and `eprintln!("{message}")` in both cases so stderr never duplicates lines.
3. Update `main()` to use `Args::try_parse()` and route all four startup refusal paths (clap `use_stderr` error, unreadable session pointer, missing subcommand, runtime/`run(args)` error) through `report_startup_refusal` before exiting with the same exit codes.
4. Run `./test -p tddy-tools-cli` and `cargo clippy -p tddy-tools-cli -- -D warnings` + `cargo fmt --all --check`.

## Implementation Milestones

- [ ] `startup_refusal_logging.rs` acceptance tests passing
- [ ] Existing `tddy-tools-cli` test suites (`cli_integration`, `fs_port`, etc.) passing

## Testing Plan

### Testing Strategy
- **Primary Test Level**: Binary acceptance tests (`assert_cmd` / `cargo_bin_cmd!("tddy-tools")`) in `packages/tddy-tools-cli/tests/startup_refusal_logging.rs`.
- **Why**: `init_logging()`, `LogFile`, `Args::try_parse()`, and `std::process::exit` are binary entry-point behaviours that must be verified end-to-end against the real `TDDY_TOOLS_LOG_FILE` on disk.

### Coverage Requirements
- [ ] Unreadable / dead-owner pointer refusal written to `TDDY_TOOLS_LOG_FILE` and stderr, exit 1
- [ ] `--mcp` startup error (malformed `TDDY_SUBAGENTS_JSON`) written to `TDDY_TOOLS_LOG_FILE` and stderr, exit 1
- [ ] Missing subcommand and invalid CLI flag written to `TDDY_TOOLS_LOG_FILE`, exit 2; `--help` exits 0 without logging error
- [ ] No duplicate stderr line when `TDDY_TOOLS_LOG_FILE` is unset

## Acceptance Tests

### tddy-tools-cli
- [ ] **Integration**: `unreadable_session_pointer_refusal_is_written_to_the_log_file_and_stderr` (`packages/tddy-tools-cli/tests/startup_refusal_logging.rs`)
- [ ] **Integration**: `mcp_startup_error_is_written_to_the_log_file_before_exiting` (`packages/tddy-tools-cli/tests/startup_refusal_logging.rs`)
- [ ] **Integration**: `missing_subcommand_and_invalid_flag_are_logged_while_help_is_not` (`packages/tddy-tools-cli/tests/startup_refusal_logging.rs`)
- [ ] **Integration**: `refusal_without_a_log_file_prints_once_to_stderr` (`packages/tddy-tools-cli/tests/startup_refusal_logging.rs`)

## Technical Debt & Production Readiness

*(Populated during development.)*

## Decisions & Trade-offs

- **Dedicated helper avoiding duplicate stderr**: Confirmed with operator ("writing through a helper"). Keeps existing CLI stderr formatting clean when `TDDY_TOOLS_LOG_FILE` is unset while guaranteeing `tddy-tools.mcp.log` records every startup refusal when set.

## Refactoring Needed

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

*(Populated during validation.)*

## References

- [PRD-2026-12-15-log-startup-refusal.md](../../ft/daemon/1-WIP/PRD-2026-12-15-log-startup-refusal.md)

## TODO

- [x] Record initial discovery (`2026-12-15-log-startup-refusal-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-tools-cli`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-tools-cli -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
