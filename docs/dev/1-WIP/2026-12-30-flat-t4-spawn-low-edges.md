# flat-t4 SL: tddy-spawn off tddy-core and tddy-remote-shell (#flat-t4 50)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-spawn` names the owner of each value it takes through `tddy-core`: `tddy-log/config`, `tddy-changeset/format`, `tddy-toolcall/api`, `tddy-agent-backend/api`.
- New library part `packages/tddy-remote-shell/streamed` (`tddy-remote-shell-streamed`): running a contract `StreamedExec` to its end within a deadline, over the streams it is handed. `tddy-remote-shell` and `tddy-spawn` both use it.
- `tddy-spawn` starts its own forked child, as it already builds and privilege-drops it.

## Rows cut

P342 `tddy-spawn` -> `tddy-core`, P344 `tddy-spawn` -> `tddy-remote-shell`.

**Left out:** none. P345 fell with #1596, P595 is #1598's, T37 is n54's.

## Boundaries

- Classes: `tddy-spawn`, `tddy-remote-shell`, `tddy-toolcall`, `tddy-agent-backend`, `tddy-log`, `tddy-agent-launch` and `tddy-coder` are deep modules. New row in `crates.json`: `tddy-remote-shell-streamed`, `library`.
- New edges:
  - `tddy-spawn` -> `tddy-remote-shell/{contract,redact,streamed}`, `tddy-log/config`, `tddy-changeset/format`, `tddy-toolcall/api`, `tddy-agent-backend/api`
  - `tddy-remote-shell` -> `tddy-remote-shell/streamed`
  - `tddy-remote-shell/streamed` -> `tddy-remote-shell/{contract,redact}`
  - `tddy-agent-launch` and `tddy-coder` -> `tddy-toolcall/api`
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: the part takes `tokio`, which the contract has.
- Size (`lines.py`, production): `tddy-spawn` 4,681, `tddy-remote-shell` 1,227 (about 130 move to the part), `tddy-toolcall` 1,223, `tddy-agent-backend` 6,857, `tddy-log` 614. `tddy-agent-launch` is over the limit already and gets one import split. Treatment: none.
- `os_user_shell.rs` is over its file budget (554, `docs/code-issues/oversized-file-os-user-shell.md`, unclaimed). The new child code goes to a submodule, so the file does not grow.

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
| #1592 (n27) | root `Cargo.toml`, `BUILD.bazel`, `Cargo.lock`, `crates.json`; the manifests of `tddy-agent-launch` and `tddy-coder`; `tddy-coder/src/run.rs` | neighbouring lines; whoever lands second updates |
| #1593 (n28) | root `Cargo.toml`, `BUILD.bazel`, `Cargo.lock`, `crates.json` | the same |
| #1598 (n26, plan only) | by its plan: `tddy-spawn/{BUILD.bazel,Cargo.toml}`, `src/spawner.rs`, `tests/usage_context_spawn.rs` | the same; the edits are different lines |
| #1600 (n35, plan only) | none in its diff | |

Needed by: n56, by the node map.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n56

## Plan

### 1. The library part `tddy-remote-shell/streamed`

From `src/child.rs` and `src/lib.rs` of `tddy-remote-shell`:

```rust
/// A writer whose shutdown drops it: a tokio `ChildStdin`'s own shutdown does not close the pipe.
pub struct ClosableStdin<W> { /* inner: Option<W> */ }
impl<W> ClosableStdin<W> { pub fn new(inner: W) -> Self; }
impl<W: AsyncWrite + Unpin> AsyncWrite for ClosableStdin<W> { /* as today */ }

pub struct LineObserver { /* line, skip */ }
impl LineObserver {
    pub fn new(skip: Option<&'static str>) -> Self;
    pub fn push(&mut self, bytes: &[u8], observer: &dyn ExecObserver);
    pub fn finish(&mut self, observer: &dyn ExecObserver);
}

/// Feeds `request.stdin` to `exec`, closes it, and collects both outputs and the exit within
/// `request.deadline`. Past it `exec` is dropped, which stops the command, and the call is `TimedOut`.
pub async fn run_to_end(
    exec: StreamedExec,
    request: ExecRequest,
    address: ShellAddress,
    observer: &dyn ExecObserver,
) -> Result<ExecOutput, RemoteShellError>;
```

`ClosableStdin` is private to `child.rs` today and concrete over `ChildStdin`. `LineObserver` and its methods are `pub(crate)`, unchanged otherwise. `run_to_end` is today:

```rust
pub async fn run_to_end(mut command: Command, program: &Path, stdin: Option<Vec<u8>>, deadline: Duration,
    address: ShellAddress, request_command: &str, observer: &dyn ExecObserver) -> Result<ChildOutput, RemoteShellError>;
```

It keeps its body from the pipes on. `ChildOutput { code, stdout, stderr }` goes: all three callers turn it into the contract's `ExecOutput { status, stdout, stderr }`.

Registration: root `Cargo.toml` members, root `BUILD.bazel` (package list and cargo files), `crates.json`; `Cargo.lock` through `//:crates_repin`. It gets a `README.md`.

Unit tests, over in-memory streams: stdin ends at end of file; both outputs and the status come back; stderr lines are told as they arrive, the last partial one too; a command past its deadline is `TimedOut`, naming its address and command head, and its exit future is dropped.

### 2. `tddy-remote-shell`

- `child.rs` keeps `stream(command: Command, program: &Path) -> Result<StreamedExec, RemoteShellError>` and `pipes_of`, now `pub(crate)`, with `ClosableStdin` from the part.
- `local.rs` and `ssh.rs`: `run_to_end(child::stream(self.command(&request.command), &self.sh)?, request, self.address(), observer)`. `ssh.rs` still maps status 255 to `Unreachable`.
- `coder/one_shot.rs` takes `LineObserver` from the part. `NoObserver` stays.
- The root `pub use child::{run_to_end, stream, ChildOutput}` goes. Nothing but `tddy-spawn` reads it.
- `docs/architecture.md` § on `child.rs`, through the changeset at wrap.

### 3. P344: every use in `tddy-spawn`

| Use | Goes to |
|---|---|
| `src/os_user_shell.rs` `ExecObserver`, `ExecOutput`, `ExecRequest`, `InteractiveCommand`, `InteractiveExit`, `RemoteShell`, `RemoteShellError`, `ShellAddress`, `StreamedExec`, `StreamedExit` | contract |
| `src/os_user_shell.rs` `command_head` | redact |
| `src/os_user_shell.rs` `run_to_end`, `ChildOutput`, in `exec_forked` | streamed; `ChildOutput` goes |
| `src/os_user_shell.rs` `stream`, in `streamed_forked` | new private `src/os_user_shell/forked_child.rs`: `pub(super) fn start(command: tokio::process::Command) -> Result<StreamedExec, RemoteShellError>`, which spawns, takes the three pipes and maps the exit code as `stream` does, naming `/bin/sh`. `exec_forked` uses it too |
| `src/brokered_user_runner.rs` `RemoteShell`, `ExecRequest`; its unit tests' `ShellAddress` | contract |
| `tests/os_user_shell.rs` `ExecRequest`, `RemoteShell` | contract |

`whole/wiring-tests` is a wiring part and keeps `tddy-remote-shell`.

### 4. P342: every use in `tddy-spawn`

| Use | Owner today | Goes to |
|---|---|---|
| `src/spawner.rs`, its unit tests, `src/spawn_worker.rs`: `LogConfig` | `tddy-log/config` | named there |
| `src/spawner.rs` `resolve_logger(&cfg, None, &cfg.default.logger)` | `tddy-log` | `cfg.loggers.get(&cfg.default.logger)`, which is what it returns when no policy names a logger |
| `src/spawner.rs` `default_log_config(None, None)` | `tddy-log` | § 5 |
| `src/spawner.rs` (4), `tests/usage_context_spawn.rs`: `session_lifecycle::unified_session_dir_path(session_base: &Path, session_id: &str) -> PathBuf` | `tddy-changeset/format`, a library | named there |
| `src/spawner.rs`, `tests/session_git_environment.rs`: `toolcall::GITHUB_SOURCE_ENV` | `tddy-toolcall` | its api, § 6 |
| `src/spawner.rs` `provider_route_file::PROVIDER_ROUTE_FILENAME` | `tddy-agent-backend` | its api, § 6 |

Five doc comments that spell a `tddy_core::` path are corrected with them.

### 5. The level of a session whose daemon has no `log:` section

`child_log_yaml_tuning(daemon_log: Option<&LogConfig>) -> (String, String)` keeps its signature, so its callers in `tddy-agent-launch` and `tddy-telegram-control` need no edit. For `None` it reads `RUST_LOG` itself and answers the level below with `CHILD_LOG_FORMAT_FALLBACK`, the same text as `tddy-log`'s default format.

`tddy-log/config` gains the pure half:

```rust
/// The level a process with no `log:` section logs at: what `rust_log` names, in any case, else `Info`.
pub fn level_without_config(rust_log: Option<&str>) -> log::LevelFilter;
```

`tddy_log::default_log_config` calls it with the variable it reads, so the daemon and the session it starts cannot disagree. The second match on lower-cased names goes: `LevelFilter::from_str` ignores case. Unit tests: each name, mixed case, an unknown word, none.

### 6. Two constants

| Item | From | To | Other callers |
|---|---|---|---|
| `pub const GITHUB_SOURCE_ENV: &str = "TDDY_GITHUB_SOURCE";` | `tddy-toolcall` `src/toolcall/github_token_client.rs` | `tddy-toolcall/api`, new module `github_source` | `tddy-agent-launch` `src/session_acting_identity.rs`; `tddy-coder` `src/run.rs`; `tddy-toolcall` `tests/github_source_from_environment.rs` |
| `pub const PROVIDER_ROUTE_FILENAME: &str = "provider-route.json";` | `tddy-agent-backend` `src/provider_route_file.rs` | `tddy-agent-backend/api` `provider_route` | `tddy-agent-backend` `tests/provider_route_file.rs` |

Those callers name the api. `toolcall/mod.rs` drops the constant from its `pub use`; `local_gh_source_value` and `parse_github_source` stay.

### 7. Manifests

`tddy-spawn/Cargo.toml` drops `tddy-core` and `tddy-remote-shell`. It gains `tddy-log-config`, `tddy-changeset-format`, `tddy-remote-shell-{contract,redact,streamed}`, and, as the manifests name no interface, `tddy-toolcall` and `tddy-agent-backend`. `tddy-agent-launch` and `tddy-coder` gain `tddy-toolcall` the same way. `tddy-core` depends on both today, so no manifest cycle appears.

### 8. Suites

None moves. These cover the changed paths: `tddy-spawn` `os_user_shell`, `brokered_user_runner`, `session_git_environment`, `usage_context_spawn`, `provider_route_file` and the unit tests; `tddy-remote-shell` `shell_contract`, `ssh_shell_acceptance`, `coder_shell_acceptance`, `recorded_shell`, `pinned_agent_shell_acceptance`, `one_ssh_spawn_site`; `tddy-toolcall` `github_source_from_environment`; `tddy-agent-backend` `provider_route_file`.

### 9. Gates

Guard; `-Dwarnings` builds and test builds of `tddy-spawn` with its wiring tests, `tddy-remote-shell` with `streamed`, `tddy-log` with `config`, `tddy-toolcall`, `tddy-agent-backend`; library builds of `tddy-agent-launch` and `tddy-coder`.

## Decisions

- **The one-shot drain is a library, not part of the contract** (the node map's proposal). The contract holds values and traits; this has a deadline and a read loop.
- **It is not a port either.** A port would be injected into every `OsUserShell`, which `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon` build in six places, and into the suites that run one. No implementation is chosen there: `tddy-spawn` already owns the child.
- **The library starts, opens and reaps nothing.** All its bytes go through the `AsyncRead` and `AsyncWrite` values it is handed, as `tddy-rpc`'s server engine does. Passing it a `tokio::process::Child` would save about 25 lines of glue in `tddy-spawn`, but would put process handling in a library. Each deep module starts its own child.
- **`default_log_config` does not move to `tddy-log/config`** (the node map's proposal): it reads `RUST_LOG` and `TDDY_QUIET`, and a library reads no environment. Only the rule from text to level moves; the reads stay in `tddy-log` and `tddy-spawn`.
- **`resolve_logger` stays in `tddy-log`.** With no policy name it is a map lookup.
- **The two constants go to their owners' apis.** `tddy-spawn` writes the route file and passes the variable, but `tddy-agent-backend` and `tddy-toolcall` own the formats. Callers are repointed, with no re-export at the old path.
- **`LOCKED_ROWS` is not edited**; the allowlist README says a cut deletes only the row's file.
- **Contract self-review:** the two deleted files are the two rows of `Rows cut`. § 3 and § 4 come from a grep of `tddy_core` and `tddy_remote_shell` over `src`, `api`, `tests` and `whole` of `tddy-spawn`; every hit is in them. All of them have a home in a library, contract or api, so no row is left out. The guard result is in the PR.

## Risks

- `run_to_end` serves every local and ssh one-shot. The timeout must still drop the child, which `kill_on_drop` ends: the exit future owns it.
- `tddy-log/config`, `tddy-toolcall/api` and `tddy-agent-backend/api` are low in the graph, so CI rebuilds much.
- `tddy-spawn` still depends on `tddy-usage`, and its tests on `tddy-coder`, until n26 and n54.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
