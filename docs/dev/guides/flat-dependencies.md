# Flat-Dependency Architecture Policy

`tddy-coder` enforces a **flat-dependency policy** across its Rust workspace, modelled on `tinker-studio` and verified on developer hosts by a Bazel guard beside `scripts/bazel-acceptance.sh`. Cargo remains the build of record and CI runs no Bazel job; Bazel enforces per-target dependency boundaries that Cargo's package-level graph cannot express.

## Target & Crate Classes

Every workspace crate in root `Cargo.toml` is classified in [`tools/flat-dependencies/crates.json`](../../../tools/flat-dependencies/crates.json). The rule applies **per Bazel target**, including targets inside the same package:

| Class | Meaning | Examples |
|---|---|---|
| `library` | Leaf library, transport adapter, or pure shared contract with no heavyweight domain orchestration. | `tddy-fs`, `tddy-rpc`, `tddy-room-client`, `tddy-daemon-extensions`, `tddy-workflow`, `tddy-task`, `tddy-service` |
| `testonly` | Library, stub, fixture binary, or test suite for tests only (also every `rust_test` target). | `tddy-testing-commons`, `tddy-room-testkit`, `tddy-git-stub`, `tddy-e2e`, `//packages/tddy-lsp:bin-fake_lsp` |
| `interface` | Any Bazel target named `api` (`//packages/<crate>/api:api`). Holds **only** port traits, value types, events, and errors — **no logic**. | `//packages/tddy-credential-sync/api:api`, `//packages/tddy-screenshare/api:api` |
| `deep_module` | Domain or subsystem implementation target. | `tddy-credential-sync`, `tddy-accounts`, `tddy-daemon-livekit`, `tddy-screenshare`, `tddy-rdp`, `tddy-session-lifecycle`, `tddy-daemon-rpc` |
| `wiring` | Composition root or executable binary that assembles concrete implementations behind ports. | `tddy-daemon`, `tddy-desktop`, `tddy-coder-cli`, `tddy-tools-cli`, `//packages/tddy-rdp:bin-tddy-rdp` |

Build scripts (`cargo_build_script` and their generated `*-build-script_` binaries) are classified as `build_script` and may depend only on `library` build-time codegen crates (such as `tddy-codegen`).

## Allowed Dependency Matrix

| Source target class | May depend on | Must never depend on |
|---|---|---|
| `library` | `library`, `interface` | `deep_module`, `wiring`, `testonly` |
| `interface` (`:api`) | `library`, `interface` | `deep_module`, `wiring`, `testonly` |
| `deep_module` | `library`, `interface` (its own `:api` and other modules' `:api`) | another `deep_module` (even inside the same package), `wiring`, `testonly` |
| `wiring` | `library`, `interface`, `deep_module`, `wiring` | `testonly` |
| `testonly` (and `rust_test`) | any class | — |
| `build_script` | `library` | `interface`, `deep_module`, `wiring`, `testonly` |

**Core rule:** a target that implements something (`deep_module`) depends only on `library` targets and other modules' `:api` targets — **never** on another implementation. Only a `wiring` node joins implementations. The rule holds **per Bazel target**, including two non-`:api` targets inside one package.

## Interfaces (`:api` Subpackages) — Cargo + Bazel Compatibility

A crate's contract lives in a **Bazel subpackage** inside the existing Cargo package — **no second `Cargo.toml`**:

```
packages/tddy-foo/
  Cargo.toml           # unchanged: Cargo compiles contract + implementation as ONE package
  BUILD.bazel          # tddy_rust_crate(name = "tddy-foo", has_api = True, ...)
  src/
    lib.rs             # dispatches `pub mod api` under Cargo vs `pub use tddy_foo_api::api` under Bazel
    ...                # implementation modules (logic)
  api/
    BUILD.bazel        # tddy_rust_api(crate_name = "tddy_foo", crates = [...], deps = [...])
    lib.rs             # 2-line Bazel crate root: `#[path = "mod.rs"] pub mod api;`
    mod.rs             # contract root: port traits, value types, events, errors (no logic)
    ...                # optional pure submodules
```

### How Cargo and Bazel compile identical paths

1. **Bazel `:api` target (`packages/<crate>/api/BUILD.bazel`):**
   - `tddy_rust_api(crate_name = "<crate_ident>", crates = [...], proc_macro_crates = [...], deps = [...])` declares `rust_library(name = "api", crate_name = "<crate_ident>", crate_root = "lib.rs")` and `filegroup(name = "api-cargo-files")`.
   - Third-party crates are selected explicitly from the parent package's manifest via `crate_deps(..., package_name = "packages/<crate>")`, so consumers of `:api` do not pull heavy implementation crates (`rusqlite`, `webrtc-sys`, `teloxide`, `ironrdp`).
   - Consumers depend on `//packages/<crate>/api` and write `use <crate_ident>::api::MyPort;` — the exact same path as under Cargo.
   - Code inside `api/` can reach only `crate::api::...` and its declared `deps`; reaching into `src/` fails `bazel build //packages/<crate>/api` immediately.

2. **Parent implementation target (`packages/<crate>/BUILD.bazel` + `src/lib.rs`):**
   - `tddy_rust_crate(..., has_api = True)` depends on `//packages/<crate>/api:api` under the alias `<crate_ident>_api`, passes `--cfg=tddy_bazel_api` (and `--check-cfg=cfg(tddy_bazel_api)`), and merges `//packages/<crate>/api:api-cargo-files` into `<name>-cargo-files` and test `package_files`.
   - `packages/<crate>/src/lib.rs` wires both builds in 9 lines with **zero `Cargo.toml` edits** and **zero `unexpected_cfgs` warnings under `cargo clippy -- -D warnings`**:

   ```rust
   #[allow(unexpected_cfgs)]
   #[path = "../api"]
   mod _api_dispatch {
       #[cfg(not(tddy_bazel_api))]
       #[path = "mod.rs"]
       pub mod api;

       #[cfg(tddy_bazel_api)]
       pub use tddy_foo_api::api;
   }
   pub use _api_dispatch::api;
   ```

   > Why the inner `mod _api_dispatch`? `rustc` evaluates an item's `#[cfg(...)]` before its own `#[allow(unexpected_cfgs)]` takes effect. Putting `#[allow(unexpected_cfgs)]` on the enclosing module silences the check for those two `#[cfg]` lines under Cargo while keeping `unexpected_cfgs` active for the rest of the crate.

3. **Diamond wiring & `dev_deps`/`bin_deps` upgrades:**
   - A wiring node depending directly on `//packages/<crate>` (impl) and on a consumer depending on `//packages/<crate>/api` links with zero duplicate-crate conflicts (`rules_rust` gives each target a distinct `-C metadata` SVH) and unifies Rust type and trait-object identity because the impl re-exports the exact `:api` rlib.
   - When a crate puts `//packages/<other>/api` in `deps` and upgrades to `//packages/<other>` in `dev_deps` (for tests) or `bin_deps` (for a wiring binary in the same package), `tddy_rust_crate` automatically drops the redundant `:api` direct dep on those test/binary targets so `rustc` never sees `E0464` (multiple direct `--extern` candidates).

### What belongs in `api/`

- Port traits (`pub trait ...`), value types (`struct` / `enum` DTOs and newtypes), event definitions, error enums, and protocol constants.
- **No logic:** no I/O, no stateful registries/mutexes, no SDK clients, no business orchestration.
- Keep `api/` free of direct disk I/O too: `tddy_fs::testing::production_code_in` scans both `src/` and `api/`.

## Package Size Budget (10,000-Line Cap)

No workspace package may exceed:
- **10,000 production lines** (all `.rs` lines under `src/` outside `#[cfg(test)]` items and test-only files, plus `api/**/*.rs` and `build.rs`), or
- **10,000 test lines** (`#[cfg(test)]` blocks, `src/**/tests*.rs`, `tests/**/*.rs`, and `benches/**/*.rs`).

Legacy packages that already exceeded 10,000 lines when this policy was adopted are frozen at their baseline counts in `tools/flat-dependencies/allowlist.json` (`size_caps`). They may not grow past their baseline ceiling, and once a package shrinks to ≤ 10,000 lines its ceiling entry becomes stale and must be deleted.

## Shrink-Only Baseline Allowlist

[`tools/flat-dependencies/allowlist.json`](../../../tools/flat-dependencies/allowlist.json) records pre-existing violations (`edge_violations`) and legacy size ceilings (`size_caps`):

- **Adding a new entry is forbidden.**
- **Stale entries fail the guard.** Whenever a PR cuts a violation edge (by moving a consumer onto `:api` or removing a dead dependency) or shrinks a legacy crate to ≤ 10,000 lines, that PR **must delete the corresponding allowlist entry** in the same commit.
- For crates still off Bazel (`_OFF_BAZEL`), pre-existing `Cargo.toml` violation edges are verified against `Cargo.toml` until the crate gains a `BUILD.bazel`; once on Bazel, only the live `bazel query` edges count.

## Running the Guard

Host-only Bazel check beside `scripts/bazel-acceptance.sh` (no CI job):

```bash
scripts/flat-dependencies-check.sh
scripts/bazel-acceptance.sh bazel/acceptance/flat-dependencies-policy.txt
```

`scripts/flat-dependencies-check.sh` runs `bazel query 'kind("rust_.*|cargo_build_script", //packages/...)' --output=streamed_jsonproto` under the same nix-free `CLEAN_PATH` and `--nohome_rc` as `scripts/bazel-acceptance.sh`, pipes the graph into `tools/flat-dependencies/guard.py`, and verifies:
1. Every workspace member in `Cargo.toml` is classified in `tools/flat-dependencies/crates.json`.
2. Zero unallowlisted forbidden edges exist.
3. Zero stale allowlist entries exist.
4. Every package is within its production and test line caps.

## Changeset Planning Rule (Mandatory)

Every changeset under `docs/dev/1-WIP/` **must** include a **Flat-dependency classification & edges** section that:
1. Lists the class (`library`, `testonly`, `interface`, `deep_module`, `wiring`) of every crate and Bazel target it touches.
2. Lists every dependency edge it adds (and any `:api` subpackage it splits out).
3. Explicitly confirms it adds **zero** implementation-to-implementation edges and **zero** allowlist entries (and names any allowlist entries it deletes).
