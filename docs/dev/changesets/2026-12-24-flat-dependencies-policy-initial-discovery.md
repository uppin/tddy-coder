# Initial Discovery: Flat-Dependency Policy, `:api` Subpackages, and Bazel Guard

**Date**: 2026-12-24
**Branch**: `feature/bazel-rust-3/flat-dependencies-policy` (standalone off `master`)
**Baseline commit**: `origin/master` @ `aeca289a4` (`#1339` merged — 118/136 crates on Bazel, 18 off Bazel in `#1340`–`#1348`)

> **2026-12-25:** the counts below were measured against a summary of the policy. The changeset § Gaps fixed against the source has the re-measured baseline (411 `P` + 55 `T` rows, 11 packages over the limit by `lines.py`).

## Combined Conclusions

1. **Workspace inventory (`Cargo.toml` + live `bazel query 'kind("rust_.*", //packages/...)' --output=streamed_jsonproto`):**
   - **136 Rust workspace members**: **118** currently on Bazel (`_ON_BAZEL`), **18** off Bazel (`_OFF_BAZEL`, covered by `#1340`–`#1348`).
   - Live `bazel query` over the 118 on-Bazel crates returns **1,402** `rust_*` targets (`113` `rust_library`, `23` `rust_binary`, `1,266` `rust_test`) in `< 1s` on a warm server.
   - `cargo_build_script(name = "<pkg>-build-script")` internally generates a `rust_binary` named `<pkg>-build-script_`. The guard must classify `*-build-script` / `*-build-script_` targets as `build_script` (allowed to depend only on `library` codegen crates such as `tddy-codegen`) and ignore intra-package `lib/bin -> *-build-script` edges.
   - 5-class classification across all 136 crates:
     - `library` (24): leaf libraries, pure transport adapters, and pure contracts (`tddy-fs`, `tddy-rpc`, `tddy-service`, `tddy-room-client`, `tddy-daemon-extensions`, `tddy-workflow`, `tddy-task`, `tddy-limits`, `tddy-metrics`, `tddy-log`, `tddy-git-exec`, `tddy-graph`, `tddy-pty`, `tddy-connectrpc`, `tddy-stdio`, `tddy-tauri-rpc`, `tddy-users-file`, `tddy-codegen`, `tddy-askpass`, `tddy-actions`, `tddy-usage`, `tddy-session-store`, `tddy-sandbox`, `tddy-process-capture`).
     - `testonly` (15): test-support libraries, stubs, and test suites (`tddy-acp-stub`, `tddy-demo-tui`, `tddy-e2e`, `tddy-git-stub`, `tddy-integration-tests`, `tddy-livekit-compat-tests`, `tddy-livekit-testkit`, `tddy-room-testkit`, `tddy-sandbox-fixtures`, `tddy-sandbox-testkit`, `tddy-test-hosts`, `tddy-testing-commons`, `tddy-tui-testkit`, `tddy-vm-testkit`, `tddy-workspace-bins`).
     - `wiring` (13): composition roots and standalone binaries (`tddy-daemon`, `tddy-desktop`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-remote-git-repo-cli`, `tddy-session-sync-cli`, `tddy-demo`, `tddy-demo-runner`, `tddy-sandbox-app`, `tddy-session-driver`, `tddy-vm-build`, `tddy-git-clone`, `tddy-livekit-screen-capture`).
     - `deep_module` (84): all remaining domain/subsystem implementations (including `tddy-core`, `tddy-rdp`, `tddy-vnc`, `tddy-ios-emulator`, `tddy-daemon-livekit`, `tddy-screenshare`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-telegram-control`, etc.).
     - Explicit `target_overrides` (10): 7 production executable binaries of `deep_module` lib+bin crates (`bin-tddy-index-daemon`, `bin-tddy-ios-emulator`, `bin-tddy-rdp`, `bin-tddy-sandbox-qemu`, `bin-tddy-sandbox-runner`, `bin-tddy-supervisor`, `bin-tddy-vnc`) → `wiring`; 3 test fixture binaries (`bin-fake_lsp`, `bin-stdio-echo-fixture`, `bin-execute-tool-stdio-fixture`) → `testonly`.
     - `interface`: any Bazel target named `api` under a `packages/<crate>/api` subpackage (`//packages/<crate>/api:api`), derived automatically from target name/path.
   - **Baseline violation counts (before Deliverable 1's proof split):**
     - **373** forbidden production edges across all 136 crates: **282** live on Bazel + **91** pre-existing on the 18 `_OFF_BAZEL` crates (verified against `Cargo.toml` so `#1340`–`#1348` never add an allowlist entry).
     - Includes **2** `library -> deep_module` legacy edges (`tddy-service -> tddy-core`, `tddy-service -> tddy-tui`) and **1** `deep_module -> testonly` legacy edge (`tddy-session-lifecycle -> tddy-test-hosts` via `pub mod test_util`).
     - **16** legacy packages currently exceed the 10,000-line production or 10,000-line test cap (`tddy-code-restructuring`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-git-stub`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`, `tddy-agent-backend`, `tddy-workflow-recipes`, `tddy-daemon`, `tddy-integration-tests`, `tddy-tools-cli`, `tddy-discovery`, `tddy-tools`, `tddy-coder`); recorded in `allowlist.json` as frozen shrink-only ceilings.
     - Proving `tddy_rust_api` on `tddy-credential-sync` + `tddy-accounts` cuts `//packages/tddy-accounts:tddy-accounts -> //packages/tddy-credential-sync:tddy-credential-sync`, bringing the landed baseline to **372**.

2. **Empirical Proof of the Cargo + Bazel `:api` Subpackage Mechanism (verified on `tddy-credential-sync` → `tddy-accounts` + diamond wiring test):**
   - **Subpackage layout (`packages/<crate>/api/`):**
     - `BUILD.bazel`: calls `tddy_rust_api(crate_name = "<crate_ident>", crates = [...], proc_macro_crates = [...], deps = [...])`. Uses `@crates//:defs.bzl`'s `crate_deps(..., package_name = parent_pkg)` so `:api` pulls **only** the minimal third-party crates it uses (e.g., `serde`, `thiserror`) from the parent `Cargo.toml`, without pulling heavy implementation deps (like `chacha20poly1305`, `x25519-dalek`, `rusqlite`, `webrtc-sys`).
     - `lib.rs` (2 lines): `#[path = "mod.rs"] pub mod api;` — Bazel crate root only (never compiled by Cargo).
     - `mod.rs` + submodules (e.g., `summary.rs`, `transport.rs`): pure port traits, value types, events, errors. Intra-`api` references use `crate::api::...`, which compiles identically under Cargo and Bazel.
     - Declares `api-cargo-files` filegroup, joined into the parent crate's `<name>-cargo-files` and `package_files` so `//:workspace-cargo-files` and `test-fs_port` runfiles include `api/**`.
   - **Parent crate `src/lib.rs` (6 lines, zero `Cargo.toml` edits):**
     ```rust
     #[allow(unexpected_cfgs)]
     #[path = "../api"]
     mod _api_dispatch {
         #[cfg(not(tddy_bazel_api))]
         #[path = "mod.rs"]
         pub mod api;

         #[cfg(tddy_bazel_api)]
         pub use tddy_credential_sync_api::api;
     }
     pub use _api_dispatch::api;
     ```
     - **Critical finding #1 (`unexpected_cfgs` under `-D warnings`):** Placing `#[allow(unexpected_cfgs)]` directly on the `#[cfg(not(tddy_bazel_api))]` item **failed** under Cargo-equivalent `--check-cfg=cfg(docsrs,test) -Dwarnings` because rustc evaluates an item's `#[cfg]` before its own `#[allow]`. Wrapping both branches inside `#[allow(unexpected_cfgs)] #[path = "../api"] mod _api_dispatch { ... }` silenced `unexpected_cfgs` with **zero warnings** and **zero `Cargo.toml` changes** while keeping `unexpected_cfgs` active for the rest of the crate.
     - **Critical finding #2 (diamond wiring & type unification):** A wiring `rust_test` depending directly on **both** `//packages/tddy-credential-sync:tddy-credential-sync` (impl, `crate_name = "tddy_credential_sync"`) and `//packages/tddy-accounts:tddy-accounts` (consumer depending only on `//packages/tddy-credential-sync/api:api`, also `crate_name = "tddy_credential_sync"`) compiled, linked with **zero duplicate-crate conflict**, and unified `AccountSyncSummary` and `dyn PeerTransport` across the diamond (23/23 tests passed).
     - **Critical finding #3 (`E0464` when `deps` has `:api` and `dev_deps`/`bin_deps` has impl):** Passing both `//packages/X/api` and `//packages/X` as direct deps of the same `rust_test` / `rust_binary` produced `error[E0464]: multiple candidates for rlib dependency`. Fixed cleanly in `bazel/rust.bzl` via `_drop_upgraded_apis` (drops `:api` from direct test/bin deps whenever `dev_deps`/`bin_deps` pulls the full impl `//packages/X`, and compiles `<name>-unit` directly from `srcs` instead of `crate = ":<name>"` in that case). Verified: both `tddy-accounts-unit` and `test-accounts_service_acceptance` compiled and passed with `deps = ["//packages/tddy-credential-sync/api"]` + `dev_deps = ["//packages/tddy-credential-sync"]`.
     - **Critical finding #4 (negative control — Bazel enforces `api/` isolation):** Referencing `crate::crypto::hmac_sha256` from `packages/tddy-credential-sync/api/summary.rs` failed `bazel build //packages/tddy-credential-sync/api` with `error[E0433]: failed to resolve: could not find crypto in the crate root`.
     - **Critical finding #5 (Bazel 9 `py_test` & macOS Python 3.9 compatibility):** Bazel 9 has no built-in `py_test` rule (`name 'py_test' is not defined`). A 12-line Starlark `python_test` rule (`bazel/python_test.bzl`, `rule(test = True)` invoking `python3`) runs `guard_test.py` under `bazel test` with **zero new external `MODULE.bazel` dependencies**. Using JSON (stdlib `json`, Python 3.9+ compatible) instead of `tomllib` (Python 3.11+ only) ensures `guard.py` works with macOS CLT `/usr/bin/python3` (3.9.6) and Linux Python 3.12+ alike.
     - **Critical finding #6 (`tddy-fs` `fs_port` guard):** `packages/tddy-fs/src/testing.rs::production_code_in` currently walks only `crate_dir/src`. Extending it to also walk `crate_dir/api` ensures `fs_port` guards cover `api/` code too under both Cargo and Bazel.

3. **Step 2b Cross-Check (`docs/dev/todo/` and `packages/*/docs/code-issues/`):**
   - `docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md` — Informative context for `#1340`–`#1348` (handled by `#1348`).
   - `packages/tddy-credential-sync/docs/code-issues/` and `packages/tddy-accounts/docs/code-issues/` — No claimed code issues blocking the proof split.
   - `packages/tddy-fs/docs/code-issues/` — No claimed code issues blocking the 1-line `api/` scan addition.
   - Highest `migration-to-bazel` lesson on `origin/master` (`aeca289a4`) is **65** (`#1339`); `#1354` holds **66** and `#1355` reserves **67**, so this PR reserves **68** (verify against `origin/master` at `/green`).

## Exploration 1 — Workspace Graph & Line-Count Audit

- Inspected root `Cargo.toml` (136 members), root `BUILD.bazel` (`_ON_BAZEL` = 118, `_OFF_BAZEL` = 18), `bazel/rust.bzl`, `scripts/bazel-acceptance.sh`, `MODULE.bazel`, `docs/dev/guides/bazel.md`, `.agents/skills/migration-to-bazel/SKILL.md`.
- Queried `bazelisk --nohome_rc query 'kind("rust_.*", //packages/...)' --output=streamed_jsonproto` → 1,402 targets across 118 Bazel packages.
- Verified `tddy-projects` is the only on-Bazel crate whose `BUILD.bazel` `deps` differs from `Cargo.toml` normal deps (adds leaf library `tddy-git-exec`, 0 violation).
- Measured production vs test line counts across all 136 packages; 16 legacy packages currently exceed 10,000 production or 10,000 test lines.

## Exploration 2 — Empirical `:api` Proof on `tddy-credential-sync` + `tddy-accounts`

- Prototyped `tddy_rust_api` and `tddy_rust_crate(has_api = True, bin_deps = [...])` in `bazel/rust.bzl`.
- Moved pure port/value/error contract (`AccountSyncSummary`, `PeerTransport`, `PeerId`, `RecordKey`, `PeerAdvertisement`, `SignedAdvertisement`, `WrappedRecords`, `Ack`, `TransportError`) into `packages/tddy-credential-sync/api/{BUILD.bazel,lib.rs,mod.rs,summary.rs,transport.rs}`.
- Switched `packages/tddy-accounts/BUILD.bazel` to `//packages/tddy-credential-sync/api` and updated its 3 imports to `tddy_credential_sync::api::AccountSyncSummary`.
- Verified:
  - `//packages/tddy-credential-sync/api:all`, `//packages/tddy-credential-sync:all`, `//packages/tddy-accounts:all`: **22/22 tests passed**.
  - Diamond wiring test (`//tools/_api_proof:diamond_wiring_proof`) joining impl `//packages/tddy-credential-sync` and consumer `//packages/tddy-accounts`: **PASSED**.
  - Cargo single-crate simulation (`--check-cfg=cfg(docsrs,test) -Dwarnings`, no `--cfg=tddy_bazel_api`): **compiled cleanly with 0 warnings** once wrapped in `#[allow(unexpected_cfgs)] #[path = "../api"] mod _api_dispatch`.
  - Negative control (`crate::crypto::hmac_sha256` inside `api/summary.rs`): **failed with E0433** in 0.8s.
  - Upgraded `dev_deps` edge case (`deps = ["//packages/tddy-credential-sync/api"]`, `dev_deps = ["//packages/tddy-credential-sync"]`): hit `E0464` before `_drop_upgraded_apis`, **passed 4/4** after adding `_drop_upgraded_apis` + direct `srcs` fallback for `-unit`.
  - Zero-dep Bazel 9 Starlark `python_test` rule: **passed in 0.2s**.
- Reverted all temporary prototype edits cleanly before cutting this branch.
