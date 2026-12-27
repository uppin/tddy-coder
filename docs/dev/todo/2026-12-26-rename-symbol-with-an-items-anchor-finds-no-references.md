# 2026-12-26 — `rename_symbol` with an `items` anchor is refused with `No references found at position`

**Category:** Future enhancement
**Source:** wrap of `#bazel-only-rust` restructure-bazel (PR #1405)

## The defect

A plan whose `rename_symbol` carries an `items` anchor, as `restructure anchors --items` emits it, fails
every time:

```
tddy-tools: plan is malformed: lsp: lsp server error -32602: No references found at position
```

Reproduction, on a crate whose `src/lib.rs` is `pub fn level() -> u32 { 2 }`:

```bash
tddy-tools restructure anchors crates/origin/src/lib.rs --items level    # prints the items anchor
# plan: {"op":"rename_symbol","anchor":<that anchor>,"name":"read_level"}
tddy-tools restructure apply plan.jsonl
```

## Cause

`item_anchor::lower` turns an `items` anchor into a range that starts where the first item starts
(`pub`, `fn` or a doc comment), and `rename_symbol` renames at the range's start. There is no name
there, so rust-analyzer refuses. It is not a server still loading: the run has waited for the index,
and the refusal is the same on every try. An `item` anchor with no `start` and `end` is lowered to the
item's whole range too, so it is expected to fail the same way (not run); one whose `start` points at
the name renames there.

## What it needs

`rename_symbol` over an `items` anchor has to rename at the item's name (rust-analyzer's
`documentSymbol` gives it as `selectionRange`), and refuse an anchor naming more than one item. Seen
in a Bazel workspace; the anchor lowering is the same code for a cargo one, which was not run.

Deferred from #1405 because it is not caused by it and that PR changes what builds and describes a
workspace, not how anchors are lowered.
