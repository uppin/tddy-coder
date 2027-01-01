# Flat dependencies

The planning policy for the dependency graph of the Rust packages (`packages/*`). It keeps the graph shallow, so that a
change rebuilds few packages, compilation runs in parallel, and a crate can be understood, tested and replaced on its
own. It is the policy of `tinker-studio` (`docs/architecture/flat-dependencies.md` there), adapted to this repository:
the crate names, the `api/` of a package, and Bazel as the only build of the Rust, on hosts and in CI.

Every planner reads this file before adding a crate, a part of a crate or an edge between packages. Every plan reviewer
checks a plan against it.

Two rules of the operator stand above the rest:

1. **No package has over 10,000 lines of production code, or of tests** ([_Size_](#size)).
2. **The target that implements something depends on API targets and libraries, never on another target that implements
   something** ([_The rule_](#the-rule)). It holds for each Bazel target, inside a package and between the parts of a
   crate too. Only a wiring node joins implementations.

## The classes

Every package belongs to exactly one class: a crate, or a [part](#parts-of-a-crate) of a crate. The class is recorded in
one place, [`tools/flat-dependencies/crates.json`](../../../tools/flat-dependencies/crates.json), keyed by the Cargo
package name with its path. A new package declares its class there (see [_Planning rules_](#planning-rules)). A target
named `api` is an _Interface_, whatever the class of the package it is in.

| Class (`crates.json`) | What it is | May depend on |
| --- | --- | --- |
| **Library** (`library`) or **contract** (`contract`) — a _leaf_ | A **library** is stateless code with no domain decision of its own: a data structure, a codec, arithmetic, a path layout. A **contract** holds only port traits, value types, messages and event types, with no behaviour beyond methods of its own types. | Other libraries and contracts only |
| **Library for tests** (`library_for_tests`) | What the tests of several crates need in place of a deep module: a stub, a fake, a fixture, an in-memory hub. Every target of it is `testonly = True`, so Bazel refuses a program or a library that depends on it, and the guard names one that would. | Libraries and contracts only — its own tests too |
| **Interface** (`interface`; also: _API target_) | What others may know of a module: port traits, value types, events and errors, and no logic. The target `:api` of the module (`//packages/<crate>/api`), or a crate `tddy-<module>-interface`. | Libraries, contracts and other interfaces only |
| **Deep module** (`deep_module`; a _behaviour crate_) | A crate that holds domain behaviour behind a small interface: it takes decisions, keeps state, does I/O or turns one kind of data into another. | Libraries, contracts and interfaces. **Never what implements another deep module.** |
| **Wiring node** (`wiring`; a _composition root_) | A program or adapter host that builds the modules, fills each port with an adapter, attaches listeners and chooses which implementation is used. It holds composition and translation, and takes no domain decision. | Anything |
| **Wiring node (tests only)** (`wiring_tests_only`) | A package that holds only tests which need several real modules together, or the `testonly` library that several such test programs share. | Anything; nothing but tests may depend on it |
| **Wire-protocol target** (`wire_protocol`) | The client types of a program's wire protocol, generated from the `.proto` files of the program, which are data here. Every target is `testonly`. | Nothing of this repository |
| **E2E rig** (`e2e_rig`) | A client of a program under test: it starts the program Bazel built and speaks its protocols, the way a remote client does. Every target is `testonly`. | Wire-protocol targets and other e2e rigs only. The program it drives is a runfile (`test_bins`), never an edge |

Only a wiring node may depend on a wiring node. A library or contract never depends on an interface, a deep module or a
wiring node: a type that a library needs belongs to a library.

**The rule for e2e rigs (operator decision, 2026-12-27).** A rig links the wire protocol of the program it drives and
other rigs, and no other crate of this repository. The program is a runfile, so a change in it rebuilds the program and
relinks no rig. A test that needs a crate's `:api` is not an e2e rig: it is an **integration test**, and it is named and
placed as one (`*_acceptance` next to the crates it joins). The guard refuses any other edge of a rig, and any edge of a
wire-protocol target to a crate of this repository. In the other direction only the tests of a wiring node may use a rig,
for a part of it that needs no program: `tddy-tui-testkit` reads its screens with the rig's `tddy-e2e-screen`.

**The tests of a rig have the tag `e2e`, and no other test has.** `e2e_rig = True` on its `tddy_rust_crate` sets it, and
the guard compares it with the class (`e2e_tag.py`). By the tag CI knows which tests to run when a program changed
([ci.md](./ci.md#what-runs-today)).

A library that starts to hold a domain decision, or a wiring node that starts to hold behaviour, moves to the class that
fits it. **Changing a package's class to make a violation disappear is itself a violation.** A class that is wrong may be
corrected in the open: the change gives the reason, which the code must support, under [_Corrections_](#corrections), and
names each row that leaves the allowlist by the correction and not by a cut.

**Which packages count as libraries.** A library is pure and stable: the same input gives the same result, it keeps
nothing between calls, it does no I/O, and it seldom changes, because everything above it is built again when it does. A
package that only has to be reached by others is no library; it gets an `:api`.

A `cargo_build_script` or a `rust_proc_macro` target is judged by the class of its package, like every other target.

## The rule

> A target that implements a module may depend on the API of another module. It never depends on what implements it.

When a deep module needs something from another one:

1. **It depends on the interface of the other**, its target `//packages/<other>/api` or its crate
   `tddy-<other>-interface`. If there is none, the change that needs it adds it, with only what is needed.
2. **The wiring node passes in the implementation.** It depends on the module itself, builds it, and gives it to the
   module that asked for the trait. The one that asked never builds, names or chooses it.
3. **Prefer an event to a call** when nothing is needed back. The module that owns the fact has a subscription (a
   callback or channel type) in its interface; the wiring node attaches the listener. A module never calls a listener by
   name.
4. **Shared vocabulary goes down**: a type that two deep modules both need, and that neither owns, moves to a library or
   a contract. A type that one of them owns goes to its interface.
5. **A test follows the same rule.** A test target of a deep module may depend on libraries, contracts, interfaces,
   [libraries for tests](#the-classes) and the module's own in-memory adapters — not on what implements another deep
   module, and not on a wiring node. A test that needs a real second module is a **wiring-level test** and lives in a
   [tests-only wiring package](#parts-of-a-crate). A Cargo `[dev-dependencies]` entry on another deep module, or a
   Bazel `dev_deps` that swaps an `:api` for the implementation, is such an edge.

Interfaces do not depend on each other in a circle; Bazel refuses that.

The rule is about **targets**. Two targets in one package that both implement something may not depend on each other
either: they are one target, or one of them is a library in a package of its own, or they meet at an `:api`. The guard
checks every target; it takes the class from the package, and from the name `api`. There are **no per-target class
overrides**: a program that joins implementations is in a wiring package — a `-cli` crate or a [`whole`](#parts-of-a-crate)
part — not a `rust_binary` reclassified inside a deep module.

Cross-cutting uses of a wiring node are allowed in one direction only: wiring nodes may use deep modules, deep modules may
not use wiring nodes.

## Interfaces

A deep module that no other uses needs no interface. One that is used has one. **New ones are an API target**; a crate
`tddy-<module>-interface` is the other form, for an interface an API target cannot build: `tddy-index-daemon-interface`
has a build script, which generates the index daemon's protocol.

| | An API target | A crate `tddy-<module>-interface` |
| --- | --- | --- |
| Label | `//packages/<crate>/api` (`//packages/<crate>/api:api`), or `//packages/<crate>/<part>/api` | `//packages/tddy-<module>-interface` |
| Sources | `packages/<crate>/api/`: a `BUILD.bazel` calling `tddy_rust_api(...)`, a Bazel-only root `lib.rs` (it includes `mod.rs` as `pub mod api`), the contract root `mod.rs` and its submodules. No `Cargo.toml` of its own | `packages/tddy-<module>-interface/` |
| Path in Rust | `<crate_ident>::api::…` | `tddy_<module>_interface::…` |
| Class | _Interface_, by its name; no row in `crates.json` | _Interface_, with a row |

What is in it is the same for both:

| | |
| --- | --- |
| Holds | Port traits, value types with the methods of those values, events, errors, protocol constants |
| Does not hold | Anything that does the work of the module, chooses who does it, keeps state or does I/O; a function that only passes the call on to the module |
| Depends on | Libraries, contracts, other interfaces, and few crates from outside the repository (`serde`, `thiserror`) |
| Tests | Its own unit tests, as every crate has |

- **The implementation depends on its interface and re-exports it**, so `<crate>::api::Type` is the same type for every
  caller, and a caller that is a wiring node needs no change.
- A method that only the implementation needs stays there, as a function: a crate cannot add methods to a type of
  another crate.
- A crate `tddy-<module>-interface` has a row in `crates.json` with the class `interface`. The guard takes no other name
  for one, and no such crate for a library, a contract or a wiring node. An `:api` needs no row, and a wiring node may
  have one: the parts of a crate that is split use the API of the crate, and never the crate.
- The unit tests of an `:api` (its `api-unit` target) are the interface's: the guard judges what they depend on by the
  rules of an interface, and they are no dependency of the crate on its own API.
- An `alias` is no API: the guard follows it to what it stands for.
- Keep `api/` free of direct disk I/O too: `tddy_fs_testing::production_code_in` scans `api/` beside `src/`.

### How an `api/` is built

**Adapted from the source.** `tinker-studio` gives the API a `Cargo.toml` of its own (`api/Cargo.toml`, crate
`cad_<module>_api`) and no `BUILD.bazel`: the target `:api` sits in the module's own package. This repository gives the
API a Bazel target of its own in the Bazel subpackage `packages/<crate>/api`:

```
packages/tddy-foo/
  Cargo.toml        # unchanged: Bazel reads the third-party crates from it
  BUILD.bazel       # tddy_rust_crate(name = "tddy-foo", has_api = True, ...)
  src/lib.rs        # `pub use tddy_foo_api::api;` above the re-exports of its names
  api/
    BUILD.bazel     # tddy_rust_api(crate_name = "tddy_foo", crates = [...], deps = [...])
    lib.rs          # crate root: `#[path = "mod.rs"] pub mod api;`
    mod.rs          # the contract
```

```rust
// packages/tddy-foo/src/lib.rs
pub use tddy_foo_api::api;
pub use api::AccountId;
```

- `tddy_rust_api` declares `rust_library(name = "api")` with only the third-party crates it names from the parent's
  manifest, so a consumer of `:api` does not pull the implementation's heavy crates. Code in `api/` reaches only
  `crate::api::…` and its declared `deps`: reaching into `src/` fails `bazel build //packages/<crate>/api`. That is the
  check the source gets from its separate directory.
- `tddy_rust_api` also declares `api-unit`, which runs the in-crate `#[cfg(test)]` tests of the interface. Third-party
  crates that only those tests use go in `dev_crates`. `//tools/flat-dependencies:api_unit_tests_test` fails when an
  `:api` has no such target: its tests would compile and run nowhere.
- `tddy_rust_crate(has_api = True)` depends on its `:api` and joins `api-cargo-files` into the package's Cargo file
  groups.
- A wiring node that depends on the implementation and on a consumer of `:api` links once, and the types unify, because
  the implementation re-exports the `:api` rlib.

## Size

**No package has over 10,000 lines of production code, and none over 10,000 lines of tests.** A larger one is split into
packages in directories below it until all are below. Bazel builds a target as a whole: a small target is built again
for fewer reasons, and beside others. Lines are counted without blank lines and comments, production apart from tests,
and the `api/` of a package as its own target:

```sh
python3 tools/flat-dependencies/lines.py tddy-daemon-rpc            # the working tree
python3 tools/flat-dependencies/lines.py origin/master tddy-daemon-rpc
```

The size rule is a **planning rule**, not a check of the guard: every changeset states the lines of the targets it
touches, before and after, and the treatment that applies ([rule 10](#planning-rules)). Reviewers send back a plan that
takes a target over the limit without one.

| Treatment | When | What |
| --- | --- | --- |
| **Ground-softening** | The plan shows that the work would take the target over the limit | A split that lands before the work starts |
| **Sweep** | The target passed the limit during the work | A split right after the work, planned in the PR that passed the limit |

A target from 9,000 production lines on is near the limit: the plan says what will move when the next feature comes.

**A split is a small refactor PR** that moves one part that belongs together, behind its API. The plan PR has the
changeset with the moves and the API, and the tests that fix today's behaviour where there are none. Its description has:

1. **What a one-line change rebuilds, before and after**: the targets that depend on a moved file, and the compilations
   among them. A query says it, no build is needed:

   ```sh
   bazel query "kind('rust_', rdeps(//packages/..., //packages/tddy-daemon-rpc:src/lib.rs))"
   ```

2. **The open PRs that touch the moved files.** When the split has landed, each of them gets a comment that it needs a
   rebase, and where the files went.
3. **The package it touches.** One package has one refactor at a time. Splits rank above features.

### Parts of a crate

**A part of a crate** is a package below it:

| | |
| --- | --- |
| Directory | `packages/<crate>/<part>/`, with `BUILD.bazel`, `Cargo.toml`, `README.md` and `src/`, like a crate |
| Cargo package | `<crate>-<part>`, crate name `<crate_ident>_<part>`; a member of the root `Cargo.toml` |
| Targets | `:<part>`, and `//packages/<crate>/<part>/api` when others need to know something of it |
| Registered | in `members` of the root `Cargo.toml`; in the Bazel package list of the root `BUILD.bazel`, by which the guard's query reads it; as a row `<crate>/<part>` in `crates.json` with its class |
| Tests | with the part, in its own `tests/`. A test that needs several parts together stays with the wiring node |

**A part has a use only where nothing below the top reaches it.** The part is a _Deep module_ with an `:api`. What it was
split from depends on the `:api` and takes the implementation as a value. **A small wiring part `whole`**
(`packages/<crate>/whole`, class `wiring`) puts them together, and only programs, and tests that need the part, depend on
it. A part is a _Library_ only when it is stable, and either more than one module uses it or it is the codec of a file
format.

**A part may hold only tests.** Then it has `tests/` and no `src/`, its class is _Wiring node (tests only)_, and nothing
but tests may borrow its files — `packages/<crate>/whole/<name>/` is the place for the wiring-level tests of a crate. What
several such programs share may be a part of this class too, with `src/`: a `testonly` library, so that it is compiled
once.

### Packages over the limit

Production and test lines after both split PRs, counted by `lines.py` (split PR 1 moved tests between packages;
wave-3 updates the rows it touches — see
[`docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md)).

| Package | Production | Tests |
| --- | --- | --- |
| `tddy-code-restructuring` | 39,687 | 42,292 |
| `tddy-agent-launch` | 34,711 | 20,399 |
| `tddy-daemon-rpc` | 24,803 | 48,094 |
| `tddy-session-lifecycle` | 18,986 | 54,291 |
| `tddy-git-stub` | 15,894 | 1,546 |
| `tddy-tool-engine` | 11,774 | 10,547 |
| `tddy-session-activity` | 11,512 | 15,448 |
| `tddy-host-service` | 11,503 | 8,273 |
| `tddy-daemon` | 6,170 | 17,516 |
| `tddy-integration-tests` | 0 | 13,399 |
| `tddy-tools-cli` | 284 | 10,658 |

**The order**, when it is planned: production code first, then tests. Those of different packages may run side by side.

## Depth target

**At most one implementation of a deep module on any chain, at most 5 in-repo hops from any target to a leaf, and at most
2 hops between libraries.**

The first number is the one that counts: a change inside a deep module then rebuilds that module and the wiring nodes,
and no other module. The shape is wiring → deep → interface → library chain, which costs 1 + 1 + 1 + (library chain).
An interface that depends on another interface costs one more; put the shared type down in a library where that is
right. **An interface is a hop, so a split does not make the chain shorter** — what changes is what is on the chain: one
deep module and not several.

Today (production edges, on 2026-12-25):

- The longest chain is **29 hops**, and **28 implementations of deep modules** stand on it: `tddy-desktop/src-tauri` →
  `tddy-daemon` → `tddy-daemon-rpc` → `tddy-session-lifecycle` → `tddy-agent-launch` → … → `tddy-core` → … →
  `tddy-changeset` → `tddy-session-store` → `tddy-actions` → `tddy-task` → `tddy-fs`.
- The longest library chain is **2 hops** (`tddy-tauri-rpc` → `tddy-rpc` → `tddy-limits`), meeting the target now that
  `tddy-stdio` and `tddy-metrics` are deep modules.
- Test dependencies count toward the 5 hops once the `T` rows of the allowlist are gone.

## Allowlist of today's violations

The directory [`tools/flat-dependencies/allowlist/`](../../../tools/flat-dependencies/allowlist/) holds the only edges
that break the rule, **one file per row**: `P440.json` is the row `P440`, and what a row is — `P` against `T`,
`waits_for`, the never-reused number — is in its [README](../../../tools/flat-dependencies/allowlist/README.md).
**The list may only shrink. A new row is forbidden.**

- Each row is a deep module → deep module edge between packages: `P<n>` for an edge of a program or library, `T<n>` for
  one that only tests have (`rust_test` targets and `testonly` targets).
- **The change that cuts an edge deletes the row's file, `tools/flat-dependencies/allowlist/<row>.json`, in the same
  commit** — the one file, and nothing else. [`LOCKED_ROWS` of
  `tools/flat-dependencies/guard_test.py`](../../../tools/flat-dependencies/guard_test.py), the frozen lock that makes
  a new row fail, is never edited. A row whose edge is gone, or no longer breaks the rule, fails the guard until its
  file is deleted.
- **The number of a deleted row is never used again.** `LOCKED_ROWS` holds the row number with its edge, so a number
  given to another edge fails too.
- `waits_for` names the pull request that brings a crate of the row onto Bazel. Until both crates are in the query, the
  guard cannot see the edge, and the row stands. When the crate arrives, the row is checked like any other. The rows of
  the crates still off Bazel wait for `#1340`–`#1348`.
- **No row can permit** an edge from a library, a contract, a library for tests or an interface to an implementation, an
  edge from a deep module to a wiring node, or an edge of a program or library to a library for tests. Those are cut
  before the guard can pass.

**The row files themselves are the record.** `tools/flat-dependencies/allowlist/` is the only place the current rows,
and so their number, are kept (`LOCKED_ROWS` is frozen, so it keeps the rows as they stood, not as they stand); neither
this guide nor a PR body copies counts (operator rule, 2026-12-28: a change names the rows it cut by id, never a row
total, a before/after count or a fan-in number). Which rows a change deleted is in its PR and its changeset entry under
[`docs/dev/changesets/`](../changesets/). To count them now:

```sh
python3 -c "import json, pathlib; rows = [json.loads(p.read_text()) for p in \
  pathlib.Path('tools/flat-dependencies/allowlist').glob('*.json')]; \
  print(len(rows), 'rows:', sum(x['row'][0] == 'P' for x in rows), 'P,', sum(x['row'][0] == 'T' for x in rows), 'T')"
```

`#flat-ports 3/16` (`#1473`) deleted the rows `T62`, `P455`, `P501`, `P535`, `P530`, `P542` — every edge into
`tddy-sandbox` whose caller needs only its values and pure rules. It gave `tddy-sandbox` the `:api`
`tddy-sandbox/api` and the library part `tddy-sandbox-rules`, which the deep module re-exports;
`tddy-daemon-kernel`, `tddy-sandbox-qemu`, `tddy-session-split`, `tddy-session-tool-client` and
`tddy-session-lifecycle` now depend on the `:api` alone, and `tddy-daemon-rpc`'s in-jail conversation suite moved
to `tddy-daemon-rpc/whole/wiring-tests` with the implementation dep. `tddy-sandbox`'s remaining rows (`P422`,
`P466`, `P497`, `P499`, `P504`, `P507`, `P525`) are p11's, `#flat-ports` sandbox-ports.

`#flat-ports 11/16` (`#1483`) deleted the rows `P422`, `P466`, `P497`, `P499`, `P504`, `P507`, `P525`. The
sandbox's host effects are ports in `tddy-sandbox/contract`, re-exported by the `:api`, implemented by
`tddy-sandbox`'s `SandboxEffects` and injected by the wiring crates; `tddy-sandbox/testing` is the fixture.
The runner env and egress-log helpers live in `tddy-sandbox-runner`, and the suites that need the real
implementation are in wiring-tests packages.

`#flat-ports 16/16` (`#1488`) deleted the rows `P114`, `P190`, `P273` — the kernel→caller forwarding
edges of `tddy-daemon-livekit`, `tddy-host-service` and `tddy-session-files`. The whole
peer-forwarding surface moved into the kernel's `:api`: `CommonRoom`, the typed peer calls and the
new `PeerCalls` port, the stream relay, the routing vocabulary and the daemon's two ids
(`daemon_identity`), beside the interface values p2 and p10 already put there. The three callers
depend on the `:api` (and the `tddy-daemon-kernel-config` / `-privilege` libraries) instead of the
kernel; no new part was needed, and no test moved — every test stayed in its crate and follows its
crate's new `use` paths.

### Edges no row may hold

Edges no row may hold, all cut before `#1357` (`#1359`, then `#1358`; then `#1357` → wave-3 rebase). The table is the
record:

| Split PR | Edge | Kind | Why no row may hold it |
| --- | --- | --- | --- |
| `#1358` (Split PR 1: tests & test kits) | `tddy-testing-commons` → `tddy-core` | production (test-only once `testonly`) | A library for tests depends on libraries and contracts only |
| `#1358` (Split PR 1: tests & test kits) | `tddy-testing-commons` → `tddy-git-exec` | production (test-only once `testonly`) | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-testing-commons` → `tddy-task` | production (test-only once `testonly`) | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-testing-commons` → `tddy-sandbox` | production (unused dependency) | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-test-hosts` → `tddy-actions` | production (test-only once `testonly`) | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-acp-stub` → `tddy-fs` | production (test-only once `testonly`) | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-session-lifecycle` → `tddy-test-hosts` | production (`pub mod test_util`) | A program or library has no edge to a library for tests |
| `#1358` (Split PR 1: tests & test kits) | `tddy-model-registry` → `tddy-daemon` | test-only | A deep module never depends on a wiring node |
| `#1358` (Split PR 1: tests & test kits) | `tddy-daemon-rpc` → `tddy-room-testkit` | test-only | The same: the tests that need a real hub are wiring-level tests |
| `#1358` (Split PR 1: tests & test kits) | `tddy-sandbox-darwin` → `tddy-sandbox-testkit` | test-only | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-vm` → `tddy-vm-testkit` | test-only | The same |
| `#1358` (Split PR 1: tests & test kits) | `tddy-connectrpc` → `tddy-service` | test-only | A library depends on libraries and contracts only, its tests too |
| `#1359` (Split PR 2: libraries do no I/O) | `tddy-limits` → `tddy-fs` | test-only (`tddy_fs_testing`) | A library depends on libraries and contracts only, its tests too |
| `#1359` (Split PR 2: libraries do no I/O) | `tddy-workflow` → `tddy-fs` | production (`artifact_paths` readers) | A contract holds no I/O or behaviour |
| `#1359` (Split PR 2: libraries do no I/O) | `tddy-rpc` → `tddy-metrics` | production (`instrumented.rs`) | A library depends on libraries and contracts only |

## Classification

`crates.json` has a row for each of the 136 workspace crates (`tddy-fs-testing` joined as a library for tests in
split PR 2; split PR 1 deleted `tddy-test-hosts`, folding its fixtures into `tddy-actions`): **98 deep modules, 7
libraries, 3 contracts, 13 wiring nodes, 8 libraries for tests and 7 wiring nodes
(tests only)**. A change to any class needs the
reason in its changeset and an entry under _Corrections_.

Remaining judgement calls kept as libraries for now (reclassifying `tddy-rpc` and its transport codecs would cascade
into `tddy-daemon-extensions` and `tddy-room-client`, adding ~81 rows):

| Package | What makes it doubtful | Deep dependents (rows a correction adds) |
| --- | --- | --- |
| `tddy-connectrpc`, `tddy-tauri-rpc` | Transport adapters over `tddy-rpc`: I/O | 2, 0 |

### Corrections

Made with the allowlist, on 2026-12-25. A library does no I/O, keeps no state between calls and depends on libraries
only.

- **`tddy-service`: library → deep module.** It holds the `TddyRemote`, echo and terminal services and their
  implementations: it replays agent activity through `tddy-core` and drives a `VirtualTui` of `tddy-tui`. As a library its
  edges to `tddy-core`, `tddy-tui` and (in tests) `tddy-workflow-recipes` could stand on no row, and its 40 deep
  dependents were hidden. The correction **adds** 42 `P` rows and one `T` row; none leaves.
- **Nine stateful/I-O crates: library → deep module** (operator decision, 2026-12-25; appends `P412`–`P580` and
  `T56`–`T70`, never renumbering existing rows):
  - `tddy-fs`: `DiskFs` does disk I/O and `AsyncFs` runs it on a blocking pool.
  - `tddy-task`: mutex-held `TaskRegistry` spawns and cancels tasks.
  - `tddy-git-exec`: reads `TDDY_GIT_BIN` and `PATH`, and builds the git process.
  - `tddy-sandbox`: spawns child processes (`Command::new`) and manages their pipes.
  - `tddy-stdio`: owns child-process pipes.
  - `tddy-session-store`: reads and writes session directories through `DiskFs`.
  - `tddy-actions`: runs processes through `tokio::process`.
  - `tddy-metrics`: serves `/metrics` on a `TcpListener`, holds mutex counters, and reads `/proc/{pid}/stat`.
  - `tddy-pty`: calls `openpty` and runs mutex-held I/O pumps.
- **Four additional I-O/stateful crates: library → deep module** (operator decision, 2026-12-25; appends `P581`–`P597`
  and `T71`–`T74`, never renumbering existing rows):
  - `tddy-log`: holds global `LOG_FS` state defaulting to `DiskFs` and writes log files to disk.
  - `tddy-graph`: `Session::new` builds `AsyncFs` over `DiskFs` and persists graph sessions to disk.
  - `tddy-usage`: reads agent usage files on disk through `DiskFs` and opens bundled SQLite databases.
  - `tddy-process-capture`: spawns external diagnostic commands, walks `ProcessTree` via `tddy-metrics`, and writes
    `summary.json` to disk.
- **`tddy-projects`: deep module → library** (`#flat-t4` 44, rows `P20`, `P142`, `P298` and `P220`). What was not the
  registry left the crate first: the `project.ProjectService` adapter went to `tddy-daemon-rpc`, the lookup of
  `tddy-remote-git-repo` (environment and `current_exe()`) to `tddy-daemon-kernel/config`, the values and the
  `ProjectStore` port to the contract `tddy-projects/contract`, and the ref rules to `tddy-git/contract`. What is left
  keeps nothing between calls, reaches the disk only through the `Fs` it is handed, and decides only the rules of its
  own row. `P220` (to `tddy-core`) is cut: a library may not have it.
- **`tddy-tui-testkit`: library for tests → wiring node (tests only)** (operator decision, 2026-12-25). It wraps a real
  `tddy_service::VirtualTuiSession`, and its only users were `tddy-e2e` and `tddy-livekit-compat-tests`, both tests-only
  wiring nodes (`tddy-e2e` is gone since `#e2e-rigs`: its suites are e2e rigs) — the class's own definition ("the
  `testonly` library that several such test programs share"). This clears 3 of the original 11 edges no row may hold
  (`tddy-tui-testkit` → `tddy-service`, `tddy-core`, `tddy-workflow-recipes`).
- **The class `testonly` is split in two**, as the source has it. `tddy-acp-stub`, `tddy-demo-tui`, `tddy-git-stub`,
  `tddy-livekit-testkit`, `tddy-sandbox-fixtures`, `tddy-test-hosts`, `tddy-testing-commons` and `tddy-workspace-bins`
  stand in for a module in the tests of others: **libraries for tests**. `tddy-e2e`, `tddy-integration-tests` and
  `tddy-livekit-compat-tests` hold tests of several real modules, and `tddy-room-testkit`, `tddy-sandbox-testkit`,
  `tddy-tui-testkit` and `tddy-vm-testkit` build real modules for them: **wiring nodes (tests only)**. Every target of
  both classes is `testonly = True`; that is what turns the production edges of `tddy-e2e` onto libraries for tests into
  test-only ones.
- **`tddy-daemon-extensions`, `tddy-room-client`, `tddy-workflow`: library → contract.** Their rows said "pure contract".
  The rule treats both classes alike; no row changes.
- **`tddy-sandbox-recipes`: deep module → library** (`#flat-t4`, 2026-12-31; row `P160` leaves). The code changed first: the
  plan values moved from `tddy-sandbox/api` to `tddy-sandbox/contract`, the recipes take a route as their own `JailRoute`, and
  the `otool -L` lookup moved to `tddy-daemon-sandbox`. What is left turns declared tools and a named shape into a jail plan,
  reaches the filesystem and the host's environment only through the ports it is handed, keeps nothing between calls and
  depends on libraries and contracts.
- **The ten per-target overrides are gone.** The class comes from the package and from the name `api`. The seven
  `bin-*` programs of deep modules are judged as their package; a program that joins implementations moves to a wiring
  package. The three fixture binaries get `testonly = True`, which makes their edges test-only.
- **`tddy-graph`: deep module → contract** (`#flat-t4` 36). The runner (`FlowRunner`) and the file storage
  (`FileSessionStorage`) moved into `tddy-workflow-engine`, the only crate whose production code used them. What
  is left does no I/O and keeps nothing outside its own values: port traits, values and their methods, and tasks
  that return a constant or echo a value. The class changed with the code, not instead of it. `P584`, `P597` and
  `T72` leave by this correction.

## Metrics

The graph's numbers are measured, not stored: the row files of `tools/flat-dependencies/allowlist/` are the only record of the rows
(§ Allowlist), and the queries in this section count the rest on demand. A PR that changes the graph names the rows it
cut by id — never a row total, a before/after count or a fan-in number (operator rule, 2026-12-28).

| Metric | Target |
| --- | --- |
| Deep → deep production edges (`P` rows) | 0 |
| Deep → deep test-only edges (`T` rows) | 0 |
| Edges no row may hold | 0 |
| Library, contract or interface → deep or wiring edges (production) | 0 |
| Deep module implementations on the longest chain | 1 |
| Longest chain in in-repo hops (production) | 5 |
| Longest library-to-library chain | 2 |
| Fan-in of the top 5 packages, direct dependents | libraries, contracts and interfaces may stay high but must stay small and stable; no implementation of a deep module has a deep dependent |
| Fan-in of a deep module from other deep modules | 0 |
| Share of deep modules with no deep dependency | all |
| Largest direct dependency count of one package | 10 or fewer |
| Packages over 10,000 lines (production or tests) | 0 |

An interface split changes the numbers so: the edge between the modules goes, the fan-in of the module goes to its
interface, the number of packages does not grow (an `:api` is a target, not a package), and the number of hops stays or
grows by one. A direct way to list a crate's direct in-repo dependencies, as a query and not a build:

```sh
bazel query 'filter("^//packages/", kind("rust_library", deps(//packages/tddy-daemon-rpc:tddy-daemon-rpc, 1)))'
```

## Planning rules

1. **The changeset names the classes it touches.** A changeset that adds, changes or removes a package or a dependency
   edge states, for each package it touches, its class, names the edges it adds as targets, and confirms two things in
   plain words: _it adds no edge from a deep module to the implementation of another_ and _it adds no allowlist row_.
2. **A plan that needs another deep module uses its interface, and adds the interface if it is missing.** The plan says
   what the interface holds and which wiring node passes in the implementation. "The code around it does it this way" is
   not a reason.
3. **New code is flat from the start.** A new crate, part, module or feature follows the rule even when the neighbouring
   legacy code does not.
4. **Moved code keeps its edges and gains none.** Moving code between packages — onto Bazel too — must not add an edge
   beyond those it already had.
5. **No behaviour in a wiring node, no wiring in a deep module.** A plan that adds a decision, a store or a retry policy
   to a wiring node, or that makes a deep module build, choose or name another module, is changed before it is approved.
6. **New packages and parts are declared with their class**: in the changeset, in the `README.md` first paragraph, and as
   a row in `crates.json`, in the same PR.
7. **The allowlist only shrinks.** A PR that removes an edge deletes the row's file,
   `tools/flat-dependencies/allowlist/<row>.json`. A PR that would add
   a row is rejected.
8. **Plan reviewers reject violations.** A plan or changeset that lacks the class statement, adds an edge to an
   implementation, adds an allowlist row, changes a class without a reason, or puts behaviour into an interface is sent
   back, not approved with a follow-up.
9. _(The source's rule 9 is about the parity of its CAD component with another product; it has no counterpart here. The
   number is kept so that the rules line up.)_
10. **The changeset states the size of what it touches**: for each target, its production lines before and after
    (`lines.py`), and _ground-softening_, _sweep_ or _none_ as [_Size_](#size) says. A plan that takes a target over
    10,000 lines without one of the two is sent back.
11. **A new edge names its target.** Between two packages that implement something it is the `:api` or the crate
    `-interface` of the other.

## The guard

`//tools/flat-dependencies:guard_test` takes every edge between targets of `packages/` from Bazel (a `genquery` over the
packages of the root `BUILD.bazel`, so the test needs no shell), the classes from `crates.json` and the rows from the
row files of `allowlist/`. It fails on a package without a class, a class row without a package, on an edge the rule
forbids that is not on the allowlist, on a row whose edge is gone, on a row that the frozen lock `LOCKED_ROWS` does not
hold, and on an interface crate without a deep module. An `alias` is a target like any other, so it hides nothing. A target
outside `packages/` is refused below a wiring node, because the guard does not see through it — except the files of the
root package (`//:workspace-cargo-files`, the YAML configurations) and of `//docs`, which are texts, and the tools
`//bazel:protoc`, `//bazel:ripgrep`, `//bazel:rust-analyzer` and `//bazel:zsh`, pinned downloads that hold no code
of this repository.

The dashboard bundle `//packages/tddy-web:dist` is files, not a crate. Only a wiring node may embed or serve it, as the
production desktop application does. What the bundle is made from is the business of
[the web packages' guard](bazel.md#the-web-packages).

It cannot see behaviour in an interface or in a wiring node; reviewers do. Size is not its business either: it is
[rule 10](#planning-rules).

```bash
scripts/flat-dependencies-check.sh      # bazel test of the guard and the line counter, nix-free, beside bazel-acceptance.sh
python3 tools/flat-dependencies/lines.py | head -20
```

Bazel builds the Rust on hosts and in CI; the required Rust checks run it (`.github/workflows/bazel.yml`). A PR that changes the
graph runs the check on its host and quotes the result, and CI's Bazel run confirms it.
