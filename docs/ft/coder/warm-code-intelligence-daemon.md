# Warm Code-Intelligence Daemon

**Product area:** Coder / tddy-tools
**Status:** Active
**Updated:** 2026-12-05

## Summary

**`tddy-index-daemon`** holds a warm rust-analyzer index per workspace root and serves the
restructuring and analysis operations as `code_index.CodeIndexService`, over gRPC and stdio. It is
one binary with two lifetimes: given no transport argument it runs a single operation in process and
exits; given `--grpc`, `--grpc-uds` and/or `--stdio` it serves and stays alive.

Without it, every `tddy-tools restructure` invocation pays a full crate-graph load — six to ten
minutes on this workspace — because the CLI builds its language-server registry per process. An
iterative carve is a sequence of plan-fix-retry cycles, so it pays that cost once per retry.

**Measured: a second request against a warm root is ~2,500× faster than its cold load** (865 µs
against 2.15 s, real rust-analyzer, three-crate workspace).

## Two lifetimes, one implementation

```text
tddy-index-daemon restructure check --workspace-root <dir> <plan>   # run once, exit(0|1)
tddy-index-daemon analyze complexity --workspace-root <dir> <file>  # the analysis half, likewise
tddy-index-daemon --grpc 127.0.0.1:7777                            # serve gRPC over TCP
tddy-index-daemon --grpc-uds <path>                                # serve gRPC over a Unix socket
tddy-index-daemon --stdio                                          # serve over this process's stdio
tddy-index-daemon --grpc 127.0.0.1:7777 --stdio                    # both, concurrently, one index
tddy-index-daemon --ping <path>                                    # is a daemon serving this socket?
tddy-index-daemon                                                  # error: nothing to do
```

`--ping` is a third lifetime, and the shortest: it serves nothing, runs no operation, reaches no
language server and loads no crate graph. It dials the socket, issues `Workspaces`, and exits with
whether anything answered. It exists because the two cheaper probes both lie — a pid says something
with that number is alive, and a socket **file** outlives the process that bound it — and
`run-index-daemon --status` reported healthy daemons that refused the next connection on exactly
that pair.

Single-shot calls the generated service trait **in process** — prost structs in and out, no encode or
decode — so there is one code path rather than two that must be kept in step. Several transports
share one implementation instance, so they share one warm index and one per-root request queue.

Neither a subcommand nor a transport is an error rather than a default: a process started with
nothing to serve would serve nobody, and failing fast beats coming up and waiting forever.

`--stdio` dedicates fd 1 to RPC framing. The logger is forced off stdout before it is installed, and
`--log-file` redirects fd 2 when the operator names a destination — not unconditionally, because a
parent that deliberately piped stderr is the normal `--stdio` caller and hiding its errors would be a
silent failure.

## One process, many worktrees

Every request names its `workspace_root`, and one process holds one language server per root, keyed
and reaped by `tddy-lsp`'s registry. Nothing reads the process directory.

**The benefit is total on one root and narrows sharply across several.** The hosts are cheap — a
backend registry and a document-version map per root — but the rust-analyzers are not, and two
resident on one machine compete for CPU. Measured: a second request on one warm root is ~2,500×
faster than its cold load; re-asking a root after a *different* root's graph loaded ranged from
880 ms to 3.6 s against a 2.19 s cold load, the upper end slower than cold.

Requests touching the tree or the journal are serialized per root, because two runs must not edit one
tree at once. Run state is keyed by plan, so the queue serializes access to the tree, not to a journal. `Warm`, `Workspaces` and `Complexity`
are not serialized: they touch neither, and queueing "is this root warm?" behind a 55-minute capture
would make it unanswerable.

## Plans the daemon holds

Each root has one **plan store** (see [Rust code restructuring](rust-code-restructuring.md#plan-store)),
kept across requests. `Check`, `Apply` and `PlanStatus` read the loaded plan; `Apply` loads one that is
not loaded. The applied plan's pending operations are refreshed after every operation and the plan is
written back; dirty plans reach disk within a second, and every dirty plan is flushed before a served
daemon exits on `^C` or `SIGTERM`, and before a single-shot call returns. The single-shot command line
carries `restructure load`, `unload` and `plans` as well. A write-back onto a plan whose file changed
since it was loaded is refused (`FailedPrecondition`).

**Every loaded plan stays current**, not only the one being applied (see [Live
plans](rust-code-restructuring.md#live-plans)). After each operation the daemon folds its edits into
every other plan loaded for the root, and flushes those plans too. When files change underneath it —
a checkout, a rebase, a hand edit — it compares the tree with the snapshot it took at the previous
request, tells the language server, and re-resolves each loaded plan's item anchors in the changed
files, skipping the files its own runs wrote. An operation whose item changed, vanished, or was
edited by another plan is **stale**: `ListPlans` and `PlanStatus` report it with the reason, `Check`
reports it as a finding, and `Apply` refuses it before any write. Plans nobody loaded are never
touched.

**Groups.** An `Apply` of a plan with [transactional groups](rust-code-restructuring.md#transactional-groups)
gates each group at its end and rolls it back exactly when it does not compile, as the command line
does. A group's operations are streamed as `OperationApplied` events only once the group has compiled,
each carrying the group's name (`group`, empty for an ungrouped operation); a rolled-back group streams
none. A client that goes away between a group's members has the group undone, never left half applied.
A group that fails its gate ends the stream as `FailedPrecondition`.

## The service

| RPC | Shape | Notes |
|---|---|---|
| `Warm` | server-streaming | Loads a root, searches its symbols and reports progress. Idempotent. Every phase the server reports reaches the stream; only the printed console is throttled |
| `Check` | server-streaming | Every finding in a plan, no writes. Streams one `Finding` per finding |
| `Apply` | server-streaming | Executes a plan. Streams indexing, per-operation (each naming its group, if any) and outcome events. Beside the root's rust-analyzer it reaches the server of every installed extension language a file of the plan belongs to, so an extension language's `rename_symbol` is applied through its own server |
| `Snapshot` | unary | Rewrites a plan's snapshot header to the tree as it stands and answers `{paths, rewritten, stale}`: how many files the header names, whether it differed and was replaced, and the operations of an item-anchored plan whose item changed or went (each left as written). A language server is acquired from the root's warm index **only** for a plan with item anchors, to re-resolve them; a plan with none is hashed without one, because waiting for an index the answer never consults would make a cheap command as slow as a cold one. Serialized per root, since it writes the plan file and reads the tree |
| `Anchors` | unary | An anchor a plan can carry: `items` for named items, or the `item` anchor of the innermost item enclosing `at`. The response holds the anchor's JSON (`anchor_json`) and its absolute span (`range`) |
| `PlanStatus` | unary | completed / in-flight / pending / failed, and the plan's stale operations with their reasons |
| `LoadPlans` | unary | Reads plans into the root's plan store, giving every operation an id. Answers the plans held, with operation counts and whether each is dirty |
| `UnloadPlans` | unary | Flushes and drops named plans, or all of them. Answers what remains |
| `ListPlans` | unary | The plans the root's store holds, each with its stale operations and their reasons |
| `Verify` | unary | Logical-statement comparison against a git ref; the response counts what it excused (`repointed`, `visibility_normalised`, `cfg_test_gates`) |
| `Workspaces` | unary | Which roots this process holds an index for |
| `Coverage` | server-streaming | Per-test coverage capture. Tens of minutes |
| `Report` | unary | CRAP leaderboard over a capture |
| `DuplicateTests` | server-streaming | Identical and subset coverage signatures |
| `Complexity` | unary | Per-function cyclomatic complexity of one file |
| `Definition` | unary | Where the symbol at a one-based line and byte column of a Rust file, or of an installed extension language's file, is defined |
| `References` | unary | Every reference to that symbol, its declaration included |
| `Hover` | unary | The language server's hover markdown for that symbol; unset when it has none |
| `Symbols` | unary | The symbols of a Rust file, or, when the request carries a `query`, the root's symbols matching it |
| `Diagnostics` | unary | What the language server reports wrong with one Rust file |

The navigation, symbol and diagnostic calls answer in the service's own coordinates (one-based line,
one-based byte column) and return each location relative to `workspace_root`, or as an absolute path
marked `outside_root` when it lies in a dependency or the standard library. `Definition`,
`References` and `Hover` serve Rust files and the files of an installed
[Zed extension](zed-extensions.md#language-servers) language whose server is configured, each answered by
that language's own server; `Symbols` and `Diagnostics` serve Rust files. Any other file is refused with
`InvalidArgument` — one no language claims, or one whose language has no configured server — as is a path
that is absolute or climbs out of the root. A `Symbols` request with a `query` names no file, so none
of that applies to it.

The long operations stream for two reasons. Progress happens *while* a call is in flight and has
nowhere else to go; and a stream is the only back-channel a handler gets, so **a send failing into a
dropped receiver is how the service learns its caller has gone away** and cancels the work. A unary
handler has no way to find that out.

`Warm.ready` is the stream's final message and means the root's crate graph is loaded and queryable, and,
for a Rust root, that the next reference search is fast. A per-root latch fed by rust-analyzer's own
`experimental/serverStatus` says the graph is loaded; the warm then searches the workspace's symbols and its
dependencies' itself, and fails if either search is not answered. rust-analyzer is started with cache priming
off ([why](rust-code-restructuring.md#waiting)), so without those searches the first reference search computes
what they would have. A second `Warm` of a loaded root searches again, which the server answers from what it
holds.

Measured on this repository (2760 crates in the project, a developer host, 2026-12-26), seconds from starting
the server:

| | graph loaded | warming searches | first find-references | first rename | second find-references |
|---|---|---|---|---|---|
| priming on, no searches | 45-53 | - | 38-42 | 0.5-1.5 | 2-3 |
| priming off, no searches | 4-6 | - | 114-115 | 5 | 26-27 |
| priming off, both searches (what `Warm` does) | 4 | 42 | 47 | 0.4 | 2 |

### Refusals

One mapping, in one exhaustive `match` with no catch-all arm, so a refusal cannot reach two
transports as two different codes and a new error variant is a compile error:

| Class | Meaning to a caller |
|---|---|
| `InvalidArgument` | the request is wrong — a malformed plan, code text in a plan, an unsupported operation, a file no backend handles, unparseable Rust |
| `FailedPrecondition` | the tree is wrong — an unreachable root, a relative root, a plan that is not there, a snapshot mismatch, a stale operation at or after the run's start, an existing journal, a transactional group that did not compile at its end and was rolled back, a plan that changed on disk since it was loaded, a continued run whose plan the journal cannot vouch for, a missing coverage capture |
| `DeadlineExceeded` | the caller's own deadline expired, or it cancelled; the message says how far the index got |
| `Unavailable` | the server asked to be asked again |
| `Internal` | neither caused by the caller nor fixable by them |

## Running it

```bash
eval $(./run-index-daemon --warm | grep '^export ')   # starts or reuses, warms, then exports TDDY_INDEX_SOCKET
tddy-tools restructure check plan.jsonl        # now costs the assist, not the index
eval $(./run-index-daemon | grep '^export ')   # start or reuse, leaving the crate graph unloaded
tddy-tools restructure warm                    # load this tree's crate graph into the daemon by hand
./run-index-daemon --status                    # dials the socket; non-zero if nothing answers
./run-index-daemon --stop
TDDY_INDEX_DAEMON_BIN=/path/to/tddy-index-daemon ./run-index-daemon   # run a prebuilt daemon
```

**The script does not warm its checkout unless asked.** Started or reused, the daemon holds no
language server until something uses it: the first request of a `tddy-tools restructure` run loads the
graph, and `tddy-tools restructure warm` loads it by hand. With `--warm`, once the daemon answers the
script runs `tddy-tools restructure warm` with the daemon's socket, from the checkout root, and returns
when the crate graph is queryable, so the first real request does not wait for the load silently (more
than five minutes on this workspace). The `tddy-tools` it runs is the one beside the daemon binary,
built with the daemon when the script builds it
(`scripts/bazel-bins.sh --profile debug --bin tddy-index-daemon --bin tddy-tools --out target/debug`), and, with
`TDDY_INDEX_DAEMON_BIN`, whatever sits next to that binary: when it is not an executable file the script
says so and does not warm. The client's output goes to stderr with the rest of the narration, so stdout
stays the one `export` line. A warm that fails is reported and changes nothing else: the daemon is
running, so the `export` line is still printed and the exit code is the one the start earned. `--warm`
and `--no-warm` are arguments of the script; `--no-warm` is accepted as the spelling of the default.

`tddy-tools restructure warm` dials the daemon like any other command and is refused naming
`./run-index-daemon` when `TDDY_INDEX_SOCKET` is unset, because a crate graph loaded by a process that
then exits is dropped with it. It reads the `Warm` stream until its `ready` message and treats a stream
that ends without one as a failure.

**A prebuilt daemon outlives rebuilds.** By default the script builds and runs this checkout's
`target/debug/tddy-index-daemon`, so rebuilding the checkout replaces the binary a long carve is
using. `TDDY_INDEX_DAEMON_BIN` names a binary to run instead — a release build, or a copy outside
`target/`. Nothing is built when it is set, and a path that is not an executable file is an error, never a
quiet fall back to the debug build.

**The daemon is started in a session of its own**, via `setsid` from the dev shell, and its pid is
written from inside the process that becomes the daemon rather than read from the starting shell's
`$!`. Both matter, and neither is incidental: a background job started with `nohup` alone stays in
the process group of the shell that launched it, so an agent harness, a CI step or a job-control
terminal tearing that group down takes the daemon with it — which is how several starts announced
`listening on …` and then refused the connection seconds later, leaving the socket file behind. And
`setsid` forks when its caller is already a process group leader, so `$!` names the daemon in some
shells and a wrapper in others; `--stop` reading the wrong one would kill the wrapper and orphan a
multi-gigabyte rust-analyzer.

**The daemon runs with the dev shell's whole environment**, not only its `PATH`. rust-analyzer runs
every build script and proc macro in the workspace to load `OUT_DIR` code, and the linker the nix
toolchain drives needs the shell's `NIX_*` flags and SDK: under a `PATH`-only environment those
builds fail to link inside rust-analyzer while the same `cargo check` succeeds in the dev shell, and
the index is degraded. The one part not taken is the temporary directories — `nix develop` points
them at a directory it deletes when it exits — so the daemon gets a durable one instead (the per-user
temporary directory on macOS, `/tmp` elsewhere). The log is truncated before the launch, so readiness
can never be read from the previous daemon's `listening on` line.

One daemon per checkout, keyed by a checksum of the resolved root — reusing another worktree's daemon
would run *that* worktree's restructuring code against this tree's source. Its socket, pid file and
log live under `TDDY_INDEX_RUNTIME_DIR` (default `$TMPDIR`, or that durable directory when `$TMPDIR`
is a `nix develop` one), not in the checkout, because an AF_UNIX
path is about 104 bytes and a repo-local one does not fit.

`tddy-tools restructure` uses the daemon when **`TDDY_INDEX_SOCKET`** is set and non-empty, and
otherwise spawns its own language server exactly as before. A socket that is set but unreachable is an
error, not a silent fall back to the cold path.

The two front ends produce the same console: the answer on stdout, the server's narration on stderr,
each line stamped with the time since the line before it.

## What the daemon reports about itself

Per request, at `INFO`: the method, the root it named, **whether that root was already warm**, the
outcome, and how long it took.

```text
listening on /run/tddy/index.sock
anchors arrived for `/trees/one`, which has no index yet
anchors for `/trees/one`: answered (+2.1s)
anchors arrived for `/trees/one`, which is already warm
anchors for `/trees/one`: answered (+4ms)
```

`Workspaces` logs at `DEBUG`: it names no root, does no work, and is what a dashboard polls. A root
being reaped and a caller hanging up are logged too. An operation's own progress goes to its caller's
stream, never to the log, and nothing in the process writes to stdout.

## Lifecycle

`tddy-daemon` can own the process — lazily spawned on first need, supervised, restarted when it
exits, stopped when every root has gone idle, and cancelled rather than orphaned on shutdown. It is
off unless the daemon's configuration carries an `index_daemon:` section, so an existing deployment
is unaffected, and it also requires a user resolver, like every other service the daemon assembles.

**Which rust-analyzer it runs, and with what toolchain, is configuration.** A host that is not a
developer shell — Tddy Desktop launched from the Dock, a systemd unit — has no `rust-analyzer`,
`cargo` or `rustc` on its `PATH`, and neither ships with tddy. The `index_daemon:` section names them:

```yaml
index_daemon:
  rust_analyzer_path: /path/to/rust-analyzer   # passed to tddy-index-daemon as --rust-analyzer
  env:                                         # set on the index daemon; rust-analyzer inherits it
    PATH: /toolchain/bin:/usr/bin:/bin         # where cargo and rustc are found
    # CARGO, RUSTC, RUST_SRC_PATH, RUSTUP_TOOLCHAIN — any variable rust-analyzer reads
```

For a **Bazel workspace** the daemon needs Bazel rather than cargo: `TDDY_BAZEL` in `env`, or `bazel` /
`bazelisk` on `/usr/local/bin`, `/opt/homebrew/bin` or the system directories. rust-analyzer is told what
Bazel builds, by a project generated when the server starts
([Cargo and Bazel workspaces](rust-code-restructuring.md#cargo-and-bazel-workspaces)). When a
`BUILD.bazel`, `BUILD`, `MODULE.bazel`, `*.bzl`, `Cargo.toml` or `Cargo.lock` under the root has changed
since the previous request, that request replaces the server and pays its load again — unless an operation
has the root's turn, whose server is kept and replaced by a later request. A request in flight on a
replaced server fails at once as unavailable, saying so; ask it again.

Without `rust_analyzer_path` the index daemon runs `rust-analyzer` from its own `PATH`. `env` is added to
the daemon's own environment, overriding a variable of the same name, and is one environment for every
workspace root the index daemon serves. A rust-analyzer that cannot be found is refused as
`FailedPrecondition` (`language server not found: <path>: …`), never reported as a server that exited.

Its first consumer is the web's [session code pane](../web/session-code-pane.md): tddy-daemon
forwards the pane's go-to-definition, references and hover requests to it, starting it on the first
one. The daemon authorises each request and answers `FailedPrecondition` when no `index_daemon:`
section is configured; nothing falls back to another language server.

Its second consumer is a session's own tools. When the daemon manages an index, an agent's
`LspDefinition`, `LspReferences`, `LspHover`, `LspSymbols` and `LspDiagnostics` calls are answered by
it, rooted at the session's own worktree — the one the host resolved from the session, never a path
the jail supplies — so a session and the code pane ask the same index and no second language server
is started for a Rust worktree. Tool names, argument schemas and results are those of
[Reusable LSP](reusable-lsp.md)'s tools. Without an `index_daemon:` section the tools are answered by
that executor; this is a choice of deployment, not a fallback within one — with an index configured,
that executor is never asked. `ReadLints`, which reports a whole workspace, is refused through the
index, because diagnostics are answered per file; the refusal points the agent at `LspDiagnostics`.

The same index serves a session's restructuring. An agent's `restructure_load`, `restructure_check`,
`restructure_apply`, `restructure_status`, `restructure_plans` and `restructure_anchors` calls are
answered by it, rooted at the session's own worktree and with every plan or file path bound inside it
on the host ([Rust code restructuring](rust-code-restructuring.md#entry-points) states the results).
The daemon registers the executor only when `index_daemon:` is configured, and exports the gate that
advertises the tools to a session's jail only then, so a session is never offered a tool that cannot be
served.

A worktree's index is **loaded on first use**, never at session start. Starting a session starts no
language server and no index daemon. These load a worktree's index, starting the index daemon if
nothing has: opening the session's Code pane, a go-to-definition, references or hover request, the
session agent's first code-tool call, and `tddy-tools restructure` against `TDDY_INDEX_SOCKET`. The
index keeps its progress **per worktree root**, folded from rust-analyzer's own notifications from the
moment its server starts, and `WatchRoot` follows it without starting anything — so the web's session
header and Code pane show a load whoever started it, including after the host restarted
([Indexing indicator](../web/session-code-pane.md#indexing-indicator)). A warm that fails is reported
with its reason. Navigation answers carry whether the index had loaded, so an empty answer while loading
is never read as "no definition"; an agent's `Lsp*` call answered while loading says so.

**A root's language servers are the ones its code needs.** `Warm` starts the servers
`languages_served_at(root, supports)` names:

- rust-analyzer alone for a Rust workspace (a `Cargo.toml` at the root, or a `MODULE.bazel` there
  that depends on rules_rust), even when it holds files of
  an extension language: those servers start on their first request, which navigation routes by file;
- otherwise the server of each installed extension language that has one and whose files the root
  holds (the walk skips `.git` and `target`), reported `ready` once those servers are up;
- otherwise none: a root holding nothing this host serves is refused with `FailedPrecondition` and
  starts nothing.

A root with no Rust workspace never starts rust-analyzer. A restructure run reaches rust-analyzer only
when its plan names a `.rs` file; a plan touching only an extension language's files starts none.

**Idle servers are released.** The service reaps its registry's idle language servers on a ticker
every `min(60 s, idle limit)`; the limit is 600 s in production. Before each tick it marks as used every
root that is busy, meaning an operation holds its queue or its graph is still loading, so a cold load
that takes minutes without a request is never reaped half-way. A released root reads `IDLE` to anyone
watching it, and its next use loads it again. An open Code pane keeps its root in use.

A developer can equally start the same binary by hand with `run-index-daemon`, which is the only
path that exists without a daemon installed.

## Related documentation

- [Rust code restructuring](rust-code-restructuring.md) — the operations, the plan format, waiting
- [Rust code analysis](rust-code-analysis.md) — coverage, CRAP, duplicate tests, the complexity cache
- [Reusable LSP](reusable-lsp.md) — the registry both hosts share, and what a long-lived host needs
- Package: [`packages/tddy-lsp-executor/docs/index-backed-executor.md`](../../../packages/tddy-lsp-executor/docs/index-backed-executor.md) — the executors that answer a session's `Lsp*` and `restructure_*` tools from this index
- [RPC multi-transport](rpc-multi-transport.md) — the transport contract this service is served under
- Package: [`packages/tddy-index-daemon/docs/code-index-service.md`](../../../packages/tddy-index-daemon/docs/code-index-service.md)

## Known limitations

- **Replacing a Bazel root's server interrupts a request already using it.** Navigation and symbol
  requests do not queue behind a root's tree operations, so one in flight when a build file change
  replaces the server fails as unavailable and is answered when asked again. While an operation runs on
  the root they are answered from the server it uses, which reads the build files as they were when it was
  started or last told.

- **`Warm.ready` waits for the graph to be loaded, and a degraded index still ends it.** A root whose
  index rust-analyzer reports as degraded is `ready` too; the first operation on that root is refused,
  quoting the server's message. `Workspaces` lists a root as `ready` whenever a live server holds it,
  whether or not its graph has loaded.
- **A capture stops between tests, not mid-test.** A client that hangs up is noticed within one
  test of a capture and one signature of a duplicate-test detection, and the instrumented build is
  a single unit that cannot be interrupted once it has begun — so a disconnect during the build
  costs the rest of the build.
- **Staleness is held in memory for the life of a load.** A daemon restart, or an unload and reload,
  forgets which operations were stale; item anchors are still refused at apply by the resolver's
  fingerprint check. A file deleted underneath the daemon does not make its item anchors stale, and
  `ListPlans` / `PlanStatus` see a hand edit only after the next `Check`, `Apply` or `Anchors`
  request has compared the tree.
- **`ReadLints` is not served through the index.** A session's workspace-wide diagnostics call is
  refused when the index answers its tools, because the service reports one file at a time. Backlog:
  [`2026-10-04-read-lints-is-refused-through-the-warm-index.md`](../../dev/todo/2026-10-04-read-lints-is-refused-through-the-warm-index.md).
- **A symlink inside a worktree that points outside it is followed.** The host's binding of a tool's
  file and the service's own path check both refuse `..` and absolute paths by their text; neither
  resolves symlinks.
- **Warming several worktrees at once narrows the per-root benefit**, because the resident
  rust-analyzers compete for CPU. The first use of a worktree pays its cold load, minutes on this
  workspace.
- **An orchestrator's added root is not warmed through `Warm`.** `AddLspRoot` starts the load with an
  empty symbol query through the session's `Lsp*` executor, which has no warm call; the root's first
  real query may still wait for its graph. There is no unload RPC either: a removed root is unloaded
  by idle reaping once no session queries it. Backlog:
  [`2026-11-21-add-lsp-root-warms-by-symbol-query.md`](../../dev/todo/2026-11-21-add-lsp-root-warms-by-symbol-query.md).
