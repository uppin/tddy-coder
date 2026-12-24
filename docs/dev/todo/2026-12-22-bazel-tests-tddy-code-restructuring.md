# 2026-12-22 — Bazel: `tddy-code-restructuring` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 7/11 (PR #1298, `feature/bazel-rust/restructure-git`), narrowed in `#bazel-rust-2` 15/19 (PR #1324)

## Why it was deferred

`tddy-code-restructuring` builds under Bazel and runs all of its in-crate unit tests (including the 21 `runner::tidy` / `runner::tidy::format` tests re-enabled in PR #1324 with the hermetic Rust toolchain on `PATH`) plus all 16 non-`rust-analyzer` integration tests re-enabled in PR #1324 (using `fake_lsp`, `tddy-git-stub`, and the hermetic toolchain).

The 58 files below stay excluded because every one of them was run under Bazel in PR #1324 and failed exclusively with `ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`: `tests/harness/mod.rs` spawns a live `rust-analyzer` on `PATH`, which Bazel's nix-free sandbox does not provide (`#1324`'s Boundaries exclude bringing a real language server into Bazel). cargo still runs every one of them (`./test -p tddy-code-restructuring`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-code-restructuring/tests/anchors_command_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/anchors_package_relative_path.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/apply_code_action.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/cluster_move_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/detach_method_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/escaping_types_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_facade_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_method_clean_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_method_control_flow_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_method_guard_lift_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_method_signature_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extract_variable_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/extraction_defects_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/facade_cycle_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/impl_item_anchor_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/impl_seam_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/import_pass_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/index_health_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/inline_paths_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/item_anchor_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/live_plans_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_facades_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_fidelity_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_impl_members_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_beyond_the_basics_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_creates_module_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_into_an_existing_module_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_of_an_item_the_destination_imports_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_outside_facade_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_path_attribute_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_item_paths_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_module_to_crate_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_paths_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/move_to_crate_widening_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/multi_seam_extract_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/nested_module_move_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/plan_store_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/plan_store_resume_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/prelude_shadow_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/read_fields_through_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/relative_visibility_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/rename_cross_file_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/reparent_module_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/reparent_module_beyond_the_basics_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/reparent_module_through_the_old_parents_import_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/repoint_call_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_live_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/retarget_impl_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/retarget_impl_delegator_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/same_crate_deep_check_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/same_crate_widening_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/sibling_module_paths_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/signature_assists_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/signature_rewrites_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/test_module_reference_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/transactional_groups_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |
| `packages/tddy-code-restructuring/tests/unlinked_file_acceptance.rs` | spawns live `rust-analyzer` on `PATH` (`ServerNotFound("rust-analyzer: No such file or directory (os error 2)")`) |

`bazel/acceptance/restructure-git.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns live `rust-analyzer`** — provide a hermetic `rust-analyzer` binary (pinned `http_archive` or Bazel toolchain rule) in `test_data` and put its directory on `PATH` alongside the Rust toolchain's `cargo`, `rustc`, and `rustfmt` (already wired in `packages/tddy-code-restructuring/BUILD.bazel`), then remove these 58 entries from `excluded_tests` and `bazel/acceptance/restructure-git.txt`.
