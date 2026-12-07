# 2026-12-07 — `tddy-tools restructure` cannot anchor two same-named items under different `#[cfg]`s

**Category:** Engine defect — `tddy-code-restructuring` / `tddy-tools restructure` anchors
**Source:** the `#bounds` sweep 1 of 3 (PR #1172) — decomposing `packages/tddy-desktop/src-tauri/src/lib.rs`
**Status:** Open — blocks moving either half of a cfg-paired same-named item set; the split was
completed around the pair (the pair stays in `lib.rs` by the operator's decision, option (a))

## Defect

`restructure anchors <file> --items <crate>::<module>::<name>` refuses when two top-level items in
one file share a name under different `#[cfg]` attributes:

```
Error: the index daemon refused this run (InvalidArgument): plan is malformed:
`tddy_desktop::this_process_os_user` names 2 items in packages/tddy-desktop/src-tauri/src/lib.rs
```

The `#N` source-order disambiguator that resolves several inherent `impl` blocks of one type
(`<Stack>#2`) does not extend to free functions, structs or other named items: it is refused as
"not declared … nothing there is named `this_process_os_user#1`". The `--at L:C-L:C` emission form
does not help either — it resolves the item by name first and refuses on the same ambiguity before
it ever reads the range, so no anchor can be emitted for either variant.

## Reproduced on

`packages/tddy-desktop/src-tauri/src/lib.rs` (2026-12-07, warm index daemon):
`fn this_process_os_user()` under `#[cfg(unix)]` and a second under `#[cfg(not(unix))]`, both
moving in one planned `move_item` with the daemon-hosting group. `start_daemon`, `exit_on_sigterm`
and `stop_daemon` (unambiguous names in the same group) anchored and moved fine.

## Consequence

A cfg-paired item set cannot leave a file by engine move, so a file whose only remaining oversize
is such a pair cannot be brought under the 500-production-line budget by the engine alone. Hand
moving is barred by the restructure rules, so the pair stays put and the record stays open (or is
closed around it when the file lands under budget regardless — #1172's case).

## What would close it

Let the item-anchor resolution disambiguate same-named items by source order (`#N`, mirroring the
impl-block form) or by the enclosing `#[cfg]`, and let `anchors --at` emit the anchor for the item
its range falls inside without re-resolving the ambiguous name.
