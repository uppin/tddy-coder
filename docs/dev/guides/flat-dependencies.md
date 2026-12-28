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
`tddy-<module>-interface` is the other form, and none exists today.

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

[`tools/flat-dependencies/allowlist.json`](../../../tools/flat-dependencies/allowlist.json) holds the only edges that
break the rule. **The list may only shrink. A new row is forbidden.**

- Each row is a deep module → deep module edge between packages: `P<n>` for an edge of a program or library, `T<n>` for
  one that only tests have (`rust_test` targets and `testonly` targets).
- **The change that cuts an edge deletes its row in the same commit**, there and in `MAY_STAY` of
  [`tools/flat-dependencies/guard_test.py`](../../../tools/flat-dependencies/guard_test.py), the lock that makes a new
  row fail. A row whose edge is gone, or no longer breaks the rule, fails the guard until it is deleted.
- **The number of a deleted row is never used again.** `MAY_STAY` holds the row number with its edge, so a number given to
  another edge fails too.
- `waits_for` names the pull request that brings a crate of the row onto Bazel. Until both crates are in the query, the
  guard cannot see the edge, and the row stands. When the crate arrives, the row is checked like any other. The rows of
  the 18 crates still off Bazel wait for `#1340`–`#1348`.
- **No row can permit** an edge from a library, a contract, a library for tests or an interface to an implementation, an
  edge from a deep module to a wiring node, or an edge of a program or library to a library for tests. Those are cut
  before the guard can pass.

Baseline, 2026-12-25: **597 `P` rows** (110 waiting for `#1340`–`#1348`) and **74 `T` rows** (25 waiting). Split PR 2
deleted the 4 `T` rows whose only edge was the tests' dev-dependency on `tddy-fs` (`T57`/`T65`/`T67`/`T68`, numbers never
reused), so the baseline stands at **597 `P` and 70 `T` rows**. Split PR 1 deleted no rows: its 12 edges never had
any. The proof
split of this PR cuts `tddy-accounts` → `tddy-credential-sync`, which therefore has no row. `#flat-deps` 3/15 (dead
edges) deleted 10 `P` and 12 `T` rows.

`#flat-deps 2/15` (`#1372`) deleted 7 rows (`P415`, `P471`, `P495`, `P545`, `P551`, `P579`, `T64`): 592 → 586 `P` rows and
69 → 68 `T` rows. It added the contract part `tddy-git-exec-contract`, and `tddy-git-exec`'s fan-in from other deep
modules' production edges went 21 → 15.

`#flat-deps 1/15` (`#1371`) deleted 9 rows (`P425`, `P437`, `P451`, `P494`, `P550`, `P554`, `P588`, `P589`, `P596`):
586 → 577 `P` rows; the `T` rows stay at 68. It added the contract part `tddy-fs-contract` and the library part
`tddy-fs-mem`, and `tddy-fs`'s fan-in from other deep modules' production edges went 68 → 59.

`#flat-deps 5/15` (`#1375`) deleted 6 rows (`P363`, `P420`, `P454`, `P459`, `P486`, `P591`): 563 → 557 `P` rows. It added
`tddy-metrics/api` and `tddy-automations/api`, and the tests-only parts `tddy-metrics-store/whole` and
`tddy-process-capture/whole`.

`#flat-deps 6/15` (`#1376`) deleted 9 rows (`P412`, `P429`, `P450`, `P470`, `P481`, `P485`, `P496`, `P510`, `P538`):
557 → 548 `P` rows; the `T` rows stay at 55. `tddy-fs`'s fan-in from other deep modules' production edges went
58 → 49. `tddy-supervisor` keeps `P552`: it is its own program, so its row is cut by the node that moves program
binaries into wiring parts.

`#flat-deps 4/15` (`#1374`) deleted 9 rows onto `tddy-stdio` (`P423`, `P435`, `P444`, `P456`, `P467`, `P543`, `P563`,
`P566`, `T69`): 548 → 540 `P` rows and 55 → 54 `T` rows. It added the contract part `tddy-stdio-contract`, the library
for tests `tddy-stdio-testing` and the tests-only part `tddy-tools/whole`, and `tddy-stdio`'s fan-in from other deep
modules' production edges went 12 → 4. `P553`, `P478` and `P508` stay: those crates are programs of their own.

`#flat-deps 7/15` (`#1377`) deleted 12 rows (`P419`, `P492`, `P517`, `P519`, `P524`, `P534`, `P548`, `P560`, `P570`,
`P574`, `P576`, `T63`): 540 → 529 `P` rows and 54 → 53 `T` rows. `tddy-git-exec`'s fan-in from other deep modules'
production edges went 15 → 4 (`P439`, `P462`, `P528`, `P541`).

`#flat-deps 8/15` (`#1378`) deleted 1 row (`P438`): 529 → 528 `P` rows; the `T` rows stay at 53. `tddy-fs`'s fan-in
from other deep modules' production edges went 49 → 48.

`#flat-deps 9/15` (`#1379`) deleted 6 rows (`P431`, `P513`, `P520`, `P544`, `P562`, `P578`): 528 → 522 `P` rows; the
`T` rows stay at 53. `tddy-fs`'s fan-in from other deep modules' production edges went 48 → 42.

`#flat-deps 10/15` (`#1380`) deleted 11 rows (`P414`, `P447`, `P472`, `P480`, `P483`, `P489`, `P491`, `P503`, `P512`,
`P540`, `P571`): 522 → 511 `P` rows; the `T` rows stay at 53. `tddy-fs`'s fan-in from other deep modules' production
edges went 42 → 31. `tddy-index-daemon` keeps `P477`: its own binary builds the filesystem, so its row is cut by the
node that moves program binaries into wiring parts.

`#flat-deps 11/15` (`#1381`) deleted 3 rows (`P448`, `P469`, `P573`): 511 → 508 `P` rows; the `T` rows stay at 53.
`tddy-fs`'s fan-in from other deep modules' production edges went 31 → 28. `tddy-workflow-recipes`, `tddy-discovery`
and `tddy-coding-subagent` now depend on `tddy-fs-contract` alone and take the `Fs` from their caller.

`#flat-deps 12/15` (`#1382`) deleted 6 rows (`P452`, `P453`, `P487`, `P547`, `P555`, `P567`): 508 → 502 `P` rows; the
`T` rows stay at 53. `tddy-fs`'s fan-in from other deep modules' production edges went 28 → 22. `tddy-sandbox-runner`
keeps `P505`: its own binary builds the filesystem, as with `P477`.

`#flat-deps 13/15` (`#1383`) deleted 4 rows (`P475`, `P523`, `P559`, `P575`): 502 → 498 `P` rows; the `T` rows stay
at 53. `tddy-fs`'s fan-in from other deep modules' production edges went 22 → 18. `tddy-worktree-service`,
`tddy-host-service`, `tddy-tool-engine` and `tddy-session-files` now depend on `tddy-fs-contract` (the first two also on
`tddy-fs-mem`, for their `test_util` modules) and take the `Fs` from their caller.

`#flat-deps 14/15` (`#1384`) deleted 7 rows (`P433`, `P458`, `P465`, `P473`, `P498`, `P516`, `P518`): 498 → 491 `P`
rows; the `T` rows stay at 53. `tddy-fs`'s fan-in from other deep modules' production edges went 18 → 11.
`tddy-sandbox-darwin`, `tddy-session-agents`, `tddy-daemon-sandbox`, `tddy-session-activity`, `tddy-cli-sessions`,
`tddy-daemon-livekit` and `tddy-host-roster` now depend on `tddy-fs-contract` and take the `Fs` from their caller.
`tddy-sandbox-qemu` keeps `P500`: its own binary builds the filesystem (its library takes the port).

`#flat-deps 15/15` (`#1385`) deleted 4 rows (`P418`, `P442`, `P533`, `P564`): 491 → 487 `P` rows; the `T` rows stay at
53. `tddy-fs`'s fan-in from other deep modules' production edges went 11 → 7. `tddy-agent-launch`, `tddy-coder`,
`tddy-session-split` and `tddy-tools` now depend on `tddy-fs-contract` and take the `Fs` from their caller. Seven rows
still lead to `tddy-fs`: `P461` (`tddy-daemon-rpc`), `P527` (`tddy-session-lifecycle`) and `P556`
(`tddy-telegram-control`) are libraries that still build a filesystem at their own call sites, cut by a later node;
`P477`, `P500`, `P505` and `P552` are programs that build their own filesystem.

`#flat-api 2/9` (#1457) deleted 4 rows (`P549`, `P515`, `P457`, `P577`): 487 → 483 `P`
rows; the `T` rows stay at 53. It added `tddy-task/api` and the library part `tddy-task/idle`, and
`tddy-task`'s fan-in from other deep modules' production edges went 29 → 25. `tddy-spawn` and
`tddy-session-actions` take `TaskStatus` and the child-exit channel from `tddy-task/api`;
`tddy-daemon-kernel` and `tddy-worktree-service` take `IdleTimeoutTracker` from `tddy-task-idle`.

`#flat-api` 3/9 ([#1458](https://github.com/uppin/tddy-coder/pull/1458)) deleted 3 rows (`P99`, `P224`, `T18`): 483 → 481 `P`
rows and 53 → 52 `T` rows. `tddy-credential-sync`, `tddy-remote-shell` and the tests of `tddy-host-service` now
depend on `tddy-credentials`' `:api` alone — the credential VALUES (`SecretString`, the records, the session-side
vault values, the unlock key's wire form); the vaults, the throttle and the store stay in the implementation.

### Edges no row may hold

Measured on the same graph after the operator's 2026-12-25 reclassifications: 15 edges no row may hold, all cut
before `#1357` (`#1359` cut its 3, `#1358` its 12; then `#1357` → wave-3 rebase). The table is the record:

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
  - `tddy-session-store`: reads and writes session directories through `DiskFs` and runs actions over `TaskRegistry`.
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
- **The ten per-target overrides are gone.** The class comes from the package and from the name `api`. The seven
  `bin-*` programs of deep modules are judged as their package; a program that joins implementations moves to a wiring
  package. The three fixture binaries get `testonly = True`, which makes their edges test-only.

## Metrics

Baseline measured on 2026-12-25 (master `23d90ad3d`, after the operator's reclassifications; production edges between
packages). **Record these numbers in the PR body of any PR that changes the graph, before and after.**

| Metric | Baseline | Target |
| --- | --- | --- |
| Deep → deep production edges (`P` rows) | 597 (110 waiting for `#1340`–`#1348`) | 0 |
| Deep → deep test-only edges (`T` rows) | 70 (25 waiting for `#1340`–`#1348`; 4 deleted by split PR 2; split PR 1 deleted none) | 0 |
| Edges no row may hold | **0** (12 cut in `#1358`, 3 in `#1359`) | 0 |
| Library, contract or interface → deep or wiring edges (production) | 2 (`tddy-workflow` → `tddy-fs`, `tddy-rpc` → `tddy-metrics`; cut in `#1359`) | 0 |
| Deep module implementations on the longest chain | 28 | 1 |
| Longest chain in in-repo hops (production) | 29 | 5 |
| Longest library-to-library chain | 2 (`tddy-tauri-rpc` → `tddy-rpc` → `tddy-limits`) | 2 |
| Fan-in of the top 5 packages, direct dependents | `tddy-fs` 79, `tddy-rpc` 56, `tddy-service` 47, `tddy-core` 47, `tddy-task` 33 | libraries, contracts and interfaces may stay high but must stay small and stable; no implementation of a deep module has a deep dependent |
| Fan-in of a deep module from other deep modules | `tddy-fs` 68, `tddy-service` 40, `tddy-core` 39, `tddy-task` 29, `tddy-daemon-kernel` 23, `tddy-git-exec` 20 | 0 |
| Share of deep modules with no deep dependency | 5 of 98 (5%) | all |
| Largest direct dependency count of one package | `tddy-session-lifecycle` 51 | 10 or fewer |
| Packages over 10,000 lines (production or tests) | 11 | 0 |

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
7. **The allowlist only shrinks.** A PR that removes an edge deletes its row and its `MAY_STAY` line. A PR that would add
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
packages of the root `BUILD.bazel`, so the test needs no shell), the classes from `crates.json` and the rows from
`allowlist.json`. It fails on a package without a class, a class row without a package, on an edge the rule forbids that
is not on the allowlist, on a row whose edge is gone, on a row that is not in `MAY_STAY` or a `MAY_STAY` line with no row,
and on an interface crate without a deep module. An `alias` is a target like any other, so it hides nothing. A target
outside `packages/` is refused below a wiring node, because the guard does not see through it — except the files of the
root package (`//:workspace-cargo-files`, the YAML configurations) and of `//docs`, which are texts, and the build tools
`//bazel:protoc` and `//bazel:rust-analyzer`, pinned downloads that hold no code of this repository.

It cannot see behaviour in an interface or in a wiring node; reviewers do. Size is not its business either: it is
[rule 10](#planning-rules).

```bash
scripts/flat-dependencies-check.sh      # bazel test of the guard and the line counter, nix-free, beside bazel-acceptance.sh
python3 tools/flat-dependencies/lines.py | head -20
```

Bazel builds the Rust on hosts and in CI; the required Rust checks run it (`.github/workflows/bazel.yml`). A PR that changes the
graph runs the check on its host and quotes the result, and CI's Bazel run confirms it.
