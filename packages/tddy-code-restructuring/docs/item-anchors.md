# Item anchors

How a plan names the code an operation acts on without naming the lines it sat on when the plan was
written. The product contract is
[Rust code restructuring](../../../docs/ft/coder/rust-code-restructuring.md#item-anchors); this page is how
the crate delivers it. The authoring syntax is the skill's `references/plan-schema.md`.

## The two anchor kinds

| Anchor | Names | Resolves to |
|---|---|---|
| `item` | one item by crate-rooted path, plus a range **relative to that item** | the item's range with the relative range added to its first line |
| `items` | a contiguous run of sibling items, for `extract_module` | the span from the first item's first line to the last item's last line, trivia included |

`item` carries `item`, `file`, optional `start`/`end` (line 1 is the item's first line, attributes and
doc comments included; both omitted means the item itself, at its name), `fingerprint` and `hint`.
The `hint` is an absolute line and column kept for readers and error messages. Nothing resolves
through it. `symbol` and `range` anchors remain the vocabulary of v1 plans and parse as they always did.

## Where the code lives

| Module | Responsibility |
|---|---|
| `plan.rs` | `Anchor::Item` / `Anchor::Items`, `ItemPath` (`crate::m::T::f`, `crate::m::<T as Trait>::f`), `Fingerprint`, the v1 and v2 headers, validation (a relative range must lie inside its item; `items` must be adjacent) |
| `item_anchor.rs` | What every language shares: `module_path_of` (package name from the manifest with `-` read as `_`; `lib.rs`/`main.rs` are the crate root, `a.rs` and `a/mod.rs` are module `a`), relative to absolute ranges, the fingerprint check, `resolve_item_anchors`, `item_anchor_at`, `items_anchor`, `span_of`, and the `ItemResolver` trait. `ItemResolver::module_of(root, file)` is the prefix `items_anchor` gives a bare name; its default is `module_path_of`, and a language with no module system answers `[<file>]` |
| `item_anchor/package_lookup.rs` | The nearest package that holds a path and the repo-root hint its refusal carries: `owning_package`, `repo_root_hint`, `collect_package_files` |
| `backends/rust/item_path.rs` | The Rust resolver: walks rust-analyzer's `documentSymbol` outline segment by segment (modules, types, impl blocks keyed by self type and trait) |
| `registry.rs` | Routes an item anchor — and `module_of` — to the backend that owns the file. A file no backend claims is `NoBackend`; a backend with no item resolver (`LanguageBackend::item_resolver` returns `None`) is `UnsupportedOp { op: "item anchors" }`. `BackendRegistry::extend` appends another registry's backends after its own, so the first to claim a file keeps it |
| `runner/entry_points.rs` | `open_run_resolving_anchors`, `item_anchors` (the `anchors` command), the static-check finding for item-anchored operations, `registry_with_installed` (the live registry, then `Options::installed`'s static backends) |

## Languages beyond Rust

`runner::Options::installed: Arc<SupportRegistry>` carries the supports a front end registered after
the built-ins — an installed Zed extension's languages, which `tddy-zed-extensions` loads. This crate
cannot load them itself: that crate implements `LanguageSupport`, so the dependency runs from it to
here. `restructure_cli::run_with_installed(args, installed)` is `run` with that registry; `run` passes
an empty one.

`Options::is_served_without_a_server(file)` is true when no built-in claims `file` and the installed
support that does launches no server. For such a file:

- `item_anchors` (`anchors --items` / `--at`) builds its registry from `installed.backends_static(root)`
  alone and needs no `LspClient`; `needs_lsp_client` is false for an `anchors` on it, so the cold CLI
  starts no rust-analyzer.
- A static `check` lowers, before `item_anchor_findings`, every operation whose item anchors all lie in
  such files (`lower_server_less_item_anchors`): they are resolved through the installed backends, so a
  stale fingerprint is `ItemChanged { item, file }` as in a deep check, and Cargo's prefix rule
  (`refuse_a_foreign_prefix`) never sees them.
- A deep `check` and an `anchors` over any other file route through `registry_with_installed`.

`snapshot_resolving` routes through `registry_with_installed` too, and needs no `LspClient` when every item
anchor lies in such a file (`Options::plan_item_anchors_need_a_server`, which is also what the cold CLI and the
daemon ask before starting a server for a snapshot). An `apply` routes through `registry_for_apply`: the
built-ins, then each installed language over the server the front end started for it
(`Options::installed_clients`), or over none.


## Resolution

Every item anchor is resolved **once, at run open**, against the tree the run starts on, and lowered
into the `range` and `symbol` anchors every operation already understands. From there the
`PositionLedger` carries the coordinates through the run exactly as it carries a hand-written range.

The resolver refuses — it never guesses and never searches another file — when:

| Condition | Error |
|---|---|
| the item's crate or module prefix does not match `file` | `MalformedPlan` |
| a segment is absent from the file | `MalformedPlan`, "not declared in `file`" |
| a segment matches more than one outline node (two inherent impls, a trait-member collision) | `MalformedPlan`, asking for `<T as Trait>::m` |
| a relative range lies outside its item | `MalformedPlan` |
| the item's text no longer hashes to `fingerprint` | `ItemChanged { item, file }` — `FailedPrecondition` |
| a continued run's plan does not match what the journal recorded | `PlanOutOfSync { op }` — `FailedPrecondition` |
| a continued run's journal predates write-back and the plan is item-anchored | `PlanUnverifiable { applied }` — `FailedPrecondition` |
| no backend, or no item resolver | `NoBackend`, `UnsupportedOp` |

`ItemChanged` names the item and its file. It does not name the operation, because it is raised while
the plan is resolved as a whole, before any operation runs.

**The fingerprint** is the SHA-256 of the item's whole lines, indentation included, not of the exact
server range. An edit outside the item moves it and leaves the anchor correct. An edit inside it
changes the fingerprint and is refused, because it could have moved or removed what the relative range
names. Counting relative lines from the item's first line, attributes and doc comments included, keeps
the two consistent: any edit that could shift a relative line also changes the fingerprint.

**Resolution precedes the baseline compile gate.** `open_run_resolving_anchors` is the one order both
apply loops use (the command line's and the daemon's): item anchors resolve, then the baseline
`cargo check`, then `.restructure/` is written. An item refusal therefore surfaces before minutes of
compiling and leaves no run state behind.

**A continued run resolves item anchors against the tree it continues on.** It resolves them over the
operations it will execute, after checking the plan against the journal's `plan_synced` digest
(`runner/resume.rs`): a plan whose pending anchors differ from what the journal recorded is
`PlanOutOfSync`, and a journal from before write-back cannot vouch for an item-anchored plan
(`PlanUnverifiable`). Keeping the anchors current across runs is the plan store's job; see
[plan-store.md](plan-store.md).

**What a static `check` can say about an item anchor.** A static check has no server, so it cannot
tell whether the item is there, unambiguous or unchanged. It does check the crate and module prefix
against the anchor's file (`item_anchor::prefix::refuse_a_foreign_prefix`, the same `segments_below`
rule the deep resolver applies), and a foreign prefix is the operation's one finding, in the deep
resolver's words. Otherwise each item-anchored operation gets one finding: `… anchors by item, which
only a deep check can resolve: its module prefix matches the file, and whether the item is there,
unambiguous and unchanged needs \`check --deep\``. A plan of item anchors never passes a static check
green; `check --deep` resolves them.

## The outline wait

`settled_outline` reads `documentSymbol` and believes an **empty** answer only when the server has
been observed quiescent or the index is marked loaded; otherwise it waits and polls, and a degraded
index is refused rather than vouched for. A file that genuinely defines nothing (comments only) is
therefore answered, where an unconditional wait on an empty outline never returned. The wait ends
when the caller's cancellation token fires, as every wait in this crate does, and then names where
the index got to (`IndexingIncomplete`). The daemon's `Anchors` handler carries a token that fires
when the request is dropped.

A server that never sends `experimental/serverStatus` still waits on an empty outline until its
caller stops waiting. The wait has no deadline of its own.

## Plan header, schema v2

```jsonl
{"v":2,"files":{"<path>":{"sha256":"sha256:<digest>"}}}
```

A per-file **hint**. A file whose hash drifted, or which is gone, is reported on the progress line and
the plan runs: an item anchor does not depend on the rest of the file. A v1 header
(`{"v":1,"snapshot":{…}}`) is read as written, including the `snapshot mismatch` refusal. `restructure
snapshot` rewrites the header of whichever version the plan has, and for a plan of item anchors
re-resolves each anchor too (`rebase_plan_file`; see [plan-store.md](plan-store.md#live-plans)).
A header written before 2026-10-21 may still carry a `modified` time per file: it parses, the key is
ignored, and the next rewrite omits it. A hinted file the tree no longer holds is restated as the empty
file's hash (`hint_of` → `apply::hash_file_on`), as a v1 snapshot already was, so the drift report names it
rather than the rewrite failing. The hashes and hints of a plan are rewritten whenever a refresh
touches its files.

## The `anchors` command

| Form | Emits |
|---|---|
| `anchors <file> --items A,B` | an `items` anchor for adjacent module items. A name is bare (`Alpha`), module-qualified (`krate::module::Alpha`), or `<Type>` / `<Type>#N` for an inherent `impl` block; `<Pair<A, B>>` keeps its comma |
| `anchors <file> --at L:C[-L:C]` | an `item` anchor for the innermost item enclosing the position, with the relative range, fingerprint and hint filled in |

`item_anchor::parse_item_list` is the one rule that splits an `--items` value (at the commas outside
`<…>`, trimmed, empty elements dropped), shared by the in-process CLI, the daemon's command line,
`tddy-tools` and the legacy flag parser.

In process the command returns the anchor value; through the daemon, `AnchorsResponse.anchor_json`
carries the anchor's JSON and `range` its absolute span. See
[the daemon's contract](../../tddy-index-daemon/docs/code-index-service.md).

## Testing

`tests/item_anchor_acceptance.rs` and `tests/anchors_command_acceptance.rs` drive the resolver against
small fixture crates (`tests/harness/`) through a real rust-analyzer, because what the outline says is
the point of the feature. Every refusal above has a test naming it. Unit tests cover `ItemPath`
parsing, the header codecs, relative-to-absolute ranges, module paths and the outline walk over recorded
`documentSymbol` JSON.
