# 2026-12-08 — `move_item`'s visibility survey misses types leaked through closure parameters, so a cross-module helper share ends the run at the compile gate

**Category:** Engine defect (`move_item` / `reparent_module` visibility widening)
**Found in:** PR #1173 (`#bounds` sweep 2/3, `feature/bounds/sweep-livekit`), moving the patch
parsing of `session_room.rs` into `session_room/patch_parse.rs`
**Owner:** unassigned — engine fix in `tddy-tools restructure`

## What happens

A seam splits sibling modules that share a helper whose parameter is a closure. The moved
`select_sections` takes `keep: impl Fn(&PatchSection<'_>) -> bool`; callers in the sibling
`delta_store` module pass closures `|section| section.names_any_in(…)`, whose parameter type is
inferred as the private `PatchSection`. The survey that decides what to widen reads
`textDocument/references`, which reports the call to `select_sections` but not the type
inferred at the closure's parameter position, so it widens the function and the method
(`names_any_in` → `pub(super)`) and leaves the **struct** private. The compile gate then ends
the run with six `error: type 'PatchSection<'_>' is private` at the three call sites
(`session_room/delta_store.rs:177,182,207`) and the edits stay on disk.

## Why it matters

Any seam that moves a closure-taking helper away from a caller that supplies the closure leaks
the parameter type the same way. The engine's own rule — a moved private item its callers need
is widened where it lands — cannot be satisfied by a plan: there is no field to request a
widening, and the caller-side reference the survey needs does not exist.

## Workaround used here

A hand compile-fix widening the leaked type (`pub(super) struct PatchSection<'a>` in
`session_room/patch_parse.rs`), allowed by the operator as a build-fix after a move and marked in
the code with a comment naming this entry. The moved code itself was not touched.

## Fix shape

When computing the widenings for a moved item's users, walk the moved item's signature types
recursively (closure bounds included) and widen every private type the signature names to the
narrowest scope that covers the re-pointed callers. `extract_method`'s signature generation may
have the same blind spot; not verified here.
