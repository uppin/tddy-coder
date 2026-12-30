# flat-t4 SL: tddy-spawn off tddy-core (#flat-t4 50)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-spawn` names the owner of each value it takes through `tddy-core`: `tddy-log/config`, `tddy-changeset/format`, `tddy-toolcall/api`, `tddy-agent-backend/api`.
- Two constants move to the apis of their owners, and the rule from `RUST_LOG`'s text to a level moves to `tddy-log/config`.

## Rows cut

P342 `tddy-spawn` -> `tddy-core`.

**Left out:** P344 `tddy-spawn` -> `tddy-remote-shell`, its row file unchanged; follow-up node n50b (§ 6). P345 fell with #1596, P595 is #1598's, T37 is n54's.

## Boundaries

- Classes: `tddy-spawn`, `tddy-toolcall`, `tddy-agent-backend`, `tddy-log`, `tddy-agent-launch` and `tddy-coder` are deep modules. `crates.json` is unchanged.
- New edges:
  - `tddy-spawn` -> `tddy-log/config`, `tddy-changeset/format`, `tddy-toolcall/api`, `tddy-agent-backend/api`
  - `tddy-agent-launch` and `tddy-coder` -> `tddy-toolcall/api`
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate and no new package.
- Size (`lines.py`, production): `tddy-spawn` 4,681, `tddy-toolcall` 1,223, `tddy-agent-backend` 6,857, `tddy-log` 614; a few lines each. `tddy-agent-launch` is over the limit already and gets one import split. Treatment: none.

## Placement

**Streak:** `#flat-t4` — node 50
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/spawn-low-edges`
**Why standalone:** no need on an open node.

## Dependencies

Designed against #1599, #1596 and #1595, all on master. Shared files with open PRs:

| PR | Shared files | Order |
|---|---|---|
| #1592 (n27) | `Cargo.lock`; the manifests of `tddy-agent-launch` and `tddy-coder`; `tddy-coder/src/run.rs` | neighbouring lines; whoever lands second updates |
| #1593 (n28) | `Cargo.lock` | the same |
| #1598 (n26, plan only) | by its plan: `tddy-spawn/{BUILD.bazel,Cargo.toml}`, `src/spawner.rs`, `tests/usage_context_spawn.rs` | the same; the edits are different lines |
| #1600 (n35, plan only) | none in its diff | |

Needed by: n56, by the node map.

## Draft PR contract

Commit 1 is this plan. Commit 2 deleted the row files of P342 and P344; commit 3 restores P344. `//tools/flat-dependencies:guard_test` fails on exactly the edge of P342 until `/green` cuts it. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n56

## Plan

### 1. P342: every use in `tddy-spawn`

| Use | Owner today | Goes to |
|---|---|---|
| `src/spawner.rs`, its unit tests, `src/spawn_worker.rs`: `LogConfig` | `tddy-log/config` | named there |
| `src/spawner.rs` `resolve_logger(&cfg, None, &cfg.default.logger)` | `tddy-log` | `cfg.loggers.get(&cfg.default.logger)`, which is what it returns when no policy names a logger |
| `src/spawner.rs` `default_log_config(None, None)` | `tddy-log` | § 2 |
| `src/spawner.rs` (4), `tests/usage_context_spawn.rs`: `session_lifecycle::unified_session_dir_path(session_base: &Path, session_id: &str) -> PathBuf` | `tddy-changeset/format`, a library | named there |
| `src/spawner.rs`, `tests/session_git_environment.rs`: `toolcall::GITHUB_SOURCE_ENV` | `tddy-toolcall` | its api, § 3 |
| `src/spawner.rs` `provider_route_file::PROVIDER_ROUTE_FILENAME` | `tddy-agent-backend` | its api, § 3 |

Five doc comments that name `tddy_core` are corrected with them.

### 2. The level of a session whose daemon has no `log:` section

`child_log_yaml_tuning(daemon_log: Option<&LogConfig>) -> (String, String)` keeps its signature, so its callers in `tddy-agent-launch` and `tddy-telegram-control` need no edit. For `None` it reads `RUST_LOG` itself and answers the level below with `CHILD_LOG_FORMAT_FALLBACK`, the same text as `tddy-log`'s default format.

`tddy-log/config` gains the pure half:

```rust
/// The level a process with no `log:` section logs at: what `rust_log` names, in any case, else `Info`.
pub fn level_without_config(rust_log: Option<&str>) -> log::LevelFilter;
```

`tddy_log::default_log_config` calls it with the variable it reads, so the daemon and the session it starts cannot disagree. The second match on lower-cased names goes: `LevelFilter::from_str` ignores case. Unit tests: each name, mixed case, an unknown word, none.

### 3. Two constants

| Item | From | To | Other callers |
|---|---|---|---|
| `pub const GITHUB_SOURCE_ENV: &str = "TDDY_GITHUB_SOURCE";` | `tddy-toolcall` `src/toolcall/github_token_client.rs` | `tddy-toolcall/api`, new module `github_source` | `tddy-agent-launch` `src/session_acting_identity.rs`; `tddy-coder` `src/run.rs`; `tddy-toolcall` `tests/github_source_from_environment.rs` |
| `pub const PROVIDER_ROUTE_FILENAME: &str = "provider-route.json";` | `tddy-agent-backend` `src/provider_route_file.rs` | `tddy-agent-backend/api` `provider_route` | `tddy-agent-backend` `tests/provider_route_file.rs` |

Those callers name the api. `toolcall/mod.rs` drops the constant from its `pub use`; `local_gh_source_value` and `parse_github_source` stay.

### 4. Manifests

`tddy-spawn/Cargo.toml` drops `tddy-core`. It gains `tddy-log-config`, `tddy-changeset-format` and, as the manifests name no interface, `tddy-toolcall` and `tddy-agent-backend`. `tddy-agent-launch` and `tddy-coder` gain `tddy-toolcall` the same way. `tddy-core` depends on both today, so no manifest cycle appears.

### 5. Suites and gates

No suite moves. These cover the changed paths: `tddy-spawn` `session_git_environment`, `usage_context_spawn`, `provider_route_file` and the unit tests; `tddy-toolcall` `github_source_from_environment`; `tddy-agent-backend` `provider_route_file`.

Guard; `-Dwarnings` builds and test builds of `tddy-spawn` with its wiring tests, `tddy-log` with `config`, `tddy-toolcall`, `tddy-agent-backend`; library builds of `tddy-agent-launch` and `tddy-coder`.

### 6. Follow-up node n50b: P344

`src/os_user_shell.rs` calls `run_to_end` and `stream` of `tddy-remote-shell`, which start a child, read its pipes and wait for it under a deadline. That is I/O, so it needs a port in `tddy-remote-shell/contract`, implemented by `tddy-remote-shell` and injected. The rest of the row is paths: ten contract types, and `command_head` from `tddy-remote-shell/redact`.

What the injection touches today:

| | Where |
|---|---|
| `OsUserShell::new` outside `tddy-spawn`, 5 | `tddy-agent-launch` `clone_planner.rs`, `session_ssh_key.rs`, `target_start_agent.rs`; `tddy-session-lifecycle` `user_tool_shells.rs`; `tddy-daemon` `settling_git_key_gate.rs` |
| `BackendUserRunner::new`, which builds one per run, 7 | `tddy-agent-launch` `session_acting_identity.rs`; `tddy-daemon-rpc` `catalog.rs`; `tddy-session-lifecycle` `svc_host_builders.rs`, `svc_terminal_ports.rs` (2); `tddy-daemon` `mount_host.rs`, `telegram_ports.rs` |
| Tests of `tddy-spawn` that build one | `tests/os_user_shell.rs`, `tests/brokered_user_runner.rs`, a unit test of `brokered_user_runner.rs`; those that run a command move to its `whole/wiring-tests` |
| Tests elsewhere that build one | `tddy-agent-launch` `tests/support/rig.rs` and `session_acting_identity_tests.rs`; `tddy-daemon-rpc` `tests/support/mod.rs`, `repoint_local_gh_token.rs` and two unit-test files; `tddy-session-lifecycle` `tool_session_local_gh.rs`; two files of `tddy-telegram-control/whole/wiring-tests` |

It needs the callers in `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` (P30 in n77, P148 in n86, P308 in n82) to take the `UserShells` and `UserProcesses` ports that #1599 added, instead of building the shell. Then only the wiring of `tddy-daemon` builds it in production, and the port is one more constructor argument there.

## Decisions

- **P344 is left out** (decided with the coordinator). The first plan moved the one-shot drain to a library; reading a child's pipes under a deadline is I/O, which a library may not do. A port is the right shape, but today its injection reaches 12 production sites in four crates and the suites in § 6, to cut one row. After P30, P148 and P308 it reaches only the wiring of `tddy-daemon`.
- **Its path-only uses are not repointed here**: that would edit `os_user_shell.rs` without cutting the row.
- **`default_log_config` does not move to `tddy-log/config`** (the node map's proposal): it reads `RUST_LOG` and `TDDY_QUIET`, and a library reads no environment. Only the rule from text to level moves; the reads stay in `tddy-log` and `tddy-spawn`.
- **`resolve_logger` stays in `tddy-log`.** With no policy name it is a map lookup.
- **The two constants go to their owners' apis.** `tddy-spawn` writes the route file and passes the variable, but `tddy-agent-backend` and `tddy-toolcall` own the formats. Callers are repointed, with no re-export at the old path.
- **`LOCKED_ROWS` is not edited**; the allowlist README says a cut deletes only the row's file.
- **Contract self-review:** the one deleted file is the row of `Rows cut`, and `P344.json` is byte-identical to master's. § 1 comes from a grep of `tddy_core` over `src`, `api`, `tests` and `whole` of `tddy-spawn`; every hit is in it, and each has a home in a library or an api. The guard result is in the PR.

## Risks

- `tddy-log/config`, `tddy-toolcall/api` and `tddy-agent-backend/api` are low in the graph, so CI rebuilds much.
- `tddy-spawn` still depends on `tddy-remote-shell` until n50b and on `tddy-usage`, and its tests on `tddy-coder`, until n26 and n54.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
