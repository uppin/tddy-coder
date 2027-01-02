# oversized-file: test_binary.rs — a whole operation, scanner and all, in one module

**Location:** `packages/tddy-code-restructuring/src/crate_move/test_binary.rs`
**Category:** oversized-file
**Detected:** 2026-09-19 by the `/pr-wrap` file-length gate on #498
**Metrics:** **890 production lines** (967 before the facade walk moved out) (0 before this PR) · budget 500
**Restructure:** required — `extract_module --to_file` along the three seams below
**Status:** Open — partially fixed (the lexical scanner remains); deferred from #498 with explicit developer consent
**Claimed by:** none — #612 (`#reshape 17/24`) withdrew its claim; the split is deferred by the developer (2026-10-21) to the `#reshape` sweep node, see `docs/dev/todo/2026-10-21-reshape-oversized-files-splits-deferred.md`
**Deferred by:** #498 — `#carve` 4/10 `test-homes`, see `docs/dev/todo/2026-09-19-test-binary-rs-is-950-production-lines.md`

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-19 | 950 | first detection — the file is new in #498 |
| 2026-09-19 | 966 | after `/pr-wrap`'s function-level refactor: two oversized functions split, +16 lines of doc comment. Function sizes improved, file size did not — which is why the decomposition below still stands |
| 2026-09-24 | 966 | unchanged by #527, which touched the file: `Prose` and `readable_spans` widened to `pub(crate)` because `backends/rust/early_return.rs` masks strings and comments with the same scanner. That is a second consumer of the scanner outside this file, which strengthens the case for extracting it below |
| 2026-10-02 | 966 | unchanged by #540 (`move-paths`), which widened `is_a_built_in_root`, `names_bound_in` and `segment_length` to `pub(crate)` for the new `source_scan.rs`. A second scanner now sits beside this file's line-based one, which strengthens the case for extracting it below |
| 2026-12-26 | 967 → 967 | `#flat-deps` 8/15 (#1378): signature threading only; unchanged |

| 2026-10-03 | 967 | 966 to 967, touched by #539 (`#live-plan` 7/15): a two-line non-ASCII fix in `readable_spans` (a whole character, not a byte, per step). Unchanged in kind; the decomposition below still stands |
| 2026-10-22 | 967 | unchanged by #612 (`#reshape` 17/24), which did not touch the file; measured by `tddy-tools restructure lines` (the items count #612 introduced). #612's Plan A split was deferred by the developer on 2026-10-21 to the `#reshape` sweep node; seams in `docs/dev/todo/2026-10-21-reshape-oversized-files-splits-deferred.md` |
| 2027-01-01 | 967 | unchanged by the PR that carries interface crates, which touched the file: an interface's paths are rewritten by `reexports::passed_on` and its label is found in `contract_crates.rs`, both outside this file |
| 2027-01-02 | 967 → 890 | the facade walk is `test_binary/defining.rs`, and the new grouped-`use` reader is `test_binary/grouped_use.rs`. The scanner is unchanged |

## What the gate found

The file was created by #498 at **1.9× the budget**. It is not one idea: it is the
`move_test_binary_to_crate` operation *plus* a hand-written lexical scanner it needed and nothing
else in the crate has.

The facade walk it also held is `test_binary/defining.rs`.

| Seam | What it is |
|---|---|
| The operation | `TestBinaryMove`, `read_test_binary_move`, `resolve_test_binary_move` — the three edits a move writes |
| The lexical scanner | `readable_spans`, `crate_shaped_heads`, `opens_a_path`, `names_bound_in`, `use_trees`, `record_names_bound_by`, `grouped_members`, `modules_declared_in` — separating code from comments and string literals, and tracking what a file binds |

The scanner is the larger of the two and the least specific to test binaries: it answers "what
does this Rust file name, in code, that it did not bind itself". Nothing about that is about moving
a test.

## What would close it

Extract the scanner to its own module — it is the clean cut and takes the file under budget on its
own.

Beware: the scanner is the shared definition of "code" for both the re-pointing pass and the
dependency-collection pass. Whatever it becomes must stay one definition, or the two passes can
disagree about whether a span is a comment — which is precisely the bug class #498 spent four rounds
fixing.
