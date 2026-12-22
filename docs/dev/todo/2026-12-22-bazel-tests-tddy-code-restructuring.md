# 2026-12-22 — Bazel: `tddy-code-restructuring` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 7/11 (PR #1298, `feature/bazel-rust/restructure-git`)

## Why it was deferred

`tddy-code-restructuring` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-code-restructuring`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-code-restructuring/tests/anchors_command_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/anchors_package_relative_path.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/apply_code_action.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/apply_compile_gate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/apply_preflight_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/apply_tidy_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/cluster_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/crate_move_test_modules.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/detach_method_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/escaping_types_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/every_spawn_is_recorded.rs` | spawns a child process |
| `packages/tddy-code-restructuring/tests/extract_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extract_method_clean_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extract_method_control_flow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extract_method_guard_lift_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extract_method_signature_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extract_variable_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/extraction_defects_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/facade_cycle_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/impl_item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/impl_seam_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/import_pass_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/index_health_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/inline_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/language_support_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/library_returns_its_results.rs` | spawns a child process; runs git |
| `packages/tddy-code-restructuring/tests/live_plans_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_facades_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_fidelity_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_impl_members_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_creates_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_into_an_existing_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_of_an_item_the_destination_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_outside_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_path_attribute_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_item_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_module_to_crate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/move_to_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/multi_seam_extract_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/nested_module_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/plan_store_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/plan_store_resume_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/prelude_shadow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/read_fields_through_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/read_fields_through_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/relative_visibility_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/rename_cross_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/reparent_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/reparent_module_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/reparent_module_through_the_old_parents_import_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/repoint_call_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/repoint_call_plan_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_live_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/retarget_impl_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/retarget_impl_delegator_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/retarget_impl_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/same_crate_deep_check_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/same_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/sibling_module_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/signature_assists_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/signature_rewrites_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/spawn_record_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/static_check_item_anchors.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/test_module_reference_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/transactional_groups_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/unlinked_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/verify_by_support.rs` | spawns a child process; runs git |
| `packages/tddy-code-restructuring/tests/wait_heartbeat_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-code-restructuring/tests/workspace_root_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |

`bazel/acceptance/restructure-git.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## In-crate tests skipped under Bazel

`tddy-code-restructuring-unit` skips 21 of its 1,181 in-crate tests (`unit_test_skips` in its `BUILD.bazel`): the
`runner::tidy` tests that run `cargo` (unused-import removal, the compile gate) and the `runner::tidy::format` tests
that run `rustfmt`. Both are host tools the Bazel sandbox does not provide (`No such file or directory`, os error 2).
cargo still runs them. Close them with the "spawns a child process" fix below, giving the tests a hermetic `cargo` and `rustfmt`
from the Rust toolchain as `data`.

## What would close it

- **runs a workspace binary** — the binary part is solved: `test_bins = {"fake_lsp": ":bin-fake_lsp"}` is already in this crate's `BUILD.bazel` (`#bazel-rust-2` 4/19, skill lesson 46), so a file that listed only this cause moved to `bazel/acceptance/test-bins.txt`. A test that starts `fake_lsp` after giving the child another working directory passes the path through `tddy_workspace_bins::absolute_program`. The files still listed run git or rust-analyzer as well, and close with the cause beside this one.
- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
