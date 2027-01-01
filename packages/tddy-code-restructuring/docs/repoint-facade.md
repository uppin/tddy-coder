# `repoint_facade_imports`: naming a file's paths by the crate that defines them

How the operation that re-points a file's facade imports is put together. Behaviour is in the
[feature doc](../../../docs/ft/coder/rust-code-restructuring.md#repoint_facade_imports); this page is
where the code is, how a run flows, and what its limits are.

## Shape

A module that is to move into another crate must name what it uses by the crate that **defines** it,
or the move presents an edge back to the crate it leaves. `repoint_facade_imports` applies the
[path survey](path-survey.md)'s answer to one file — or to every file of one module — and writes
nothing else.

The operation is **text-only**: it starts no server and asks none anything. The survey
(`crate_move::survey::survey_moved_file`, made reachable from `backends/rust` by the `pub(crate) mod`
on `crate_move::{survey, reexports}`) is the same textual resolver the cross-crate moves trust, so a
path through a facade is resolved to its defining path without a language server. The dispatch in
`backends/rust.rs` is one `SUPPORTED` entry, one `check` arm that calls `findings`, and one `resolve`
arm placed **before** `self.start(…)` — the operation never reaches the server-start path.

Because resolution is textual, a library-level test drives `RustBackend::resolve` and
`RustBackend::check` over a `fake_lsp`-backed client in milliseconds; one thin live binary runs
`apply` and `check --deep` through the runner with `cargo check --all-targets` as the oracle.

## `backends/rust/repoint_facade/`

| Module | Decides |
|---|---|
| `repoint_facade.rs` | the run: `findings` (the static refusals, from the plan and the text of a `symbol` anchor's file), `resolve_files` (the walk over the files), the `use`-statement and body-path edits, and `notes_of` (the account `check --deep` and `apply` print) |
| `scope.rs` | which files an anchor names — one file for a `symbol` anchor, every file of the module for an `items`/`item` anchor lowered to the `mod` declaration's range (`module_files::files_of`) |
| `rewrite.rs` | `path_edits`: which surveyed paths go through a facade of another crate (`goes_through_a_facade`), and the four preconditions a rewrite is held to; `Rewrite { written, defined_at, line, split_from_group }` |
| `declared.rs` | `Compiling`: what the file's package, and each other package that compiles the file, may name |
| `refusals.rs` | the refusals that need the code, each naming the path, the file and the line |

## Which paths are rewritten

For each file, with `origin = Destination::read(root, <owning package dir>)` and the file's module path
from `module_path_of`, the file's text is surveyed once, and `reexports::as_its_crate_offers_it` gives each
path its `defined_at`. A `SurveyedPath` is rewritten iff

- `defined_at != resolved` — the path the walk reached is not the path as resolved against the file's
  own crate, **and**
- `defining_crate` is not the crate `resolved` begins with.

So a path through a facade that forwards to a foreign crate is rewritten (`crate::config::X`, a
`self::`/`super::` path, a chain of facades, an explicit `use` of a registry crate), and so is one that
begins with a dependency's name and goes through a `pub use` there (`mid::config::X` where `mid` holds
`pub use kernel::config;`). A path to an item the crate defines itself, an **in-crate** facade
(`pub use inner::Thing`) and a path to what a dependency itself defines are untouched.

A file outside the library (`Destination::library_holds` says no: `tests/`, `examples/`, `benches/`,
`src/main.rs`, `src/bin/`) is surveyed by `survey::survey_file_beside_the_library`. It is a crate of its
own, or part of one, so its `crate::`, `self::` and `super::` paths are skipped and the library is a crate
it names. In the first three every path counts as a test's, so a dev-dependency may be named.

The defining path is `defined_at`, the walk's textual answer — child module, defined item, explicit
`use`, then globs that confirm the name, cycle-safe, across path dependencies. Where the item's crate
passes it on from a module of its own, the path is the one the last crate-to-crate `pub use` names
(`kernel::Key` for `mod hidden; pub use hidden::Key;`), because the module may be private. A path the walk cannot
see further into comes back as written, so it is not rewritten. This is deliberately not
rust-analyzer's `goto_definition`: a macro-generated or registry-internal re-export is not seen and
stays as written, which is the survey's stated limit.

## The four preconditions

A path that passes the condition above is held to four preconditions. When one fails, a path of the
library through its own facade is refused — naming the path, the file and the line, with nothing written —
because a move would find it an edge back. A path through another crate's facade, and any path of a file
outside the library, still resolves where it is, so it is left as written and the same sentence is a note
(`rewrite::Decided::left`):

1. **The defining crate is declared by the package.** `[dependencies]`, or either table when the path sits
   under `#[cfg(test)]` (`declares_dependency_in_either_table`), or the package's `BUILD.bazel` for an
   interface, which no manifest names (`contract_crates::ContractCrates`). Where the workspace builds with
   Bazel, a workspace crate must be listed in `BUILD.bazel` too (`crate_move::unlisted::Unlisted`): a
   manifest may declare an implementation that stands in for its interface. A package below the file's own
   that compiles the file too, by `#[path]` (`<crate>/whole/<part>`), must have the crate as well. A crate the walk
   reached across a path dependency but the package does not name directly is a refusal, not a new
   manifest line — that is the cross-crate moves' manifest pass.
2. **The path is spelled on one line without a comment inside it.** A byte replacement cannot address
   a path split across whitespace or carrying a comment (`spelled_on_one_line`).
3. **In a body, the last segment is unchanged by following the facade.** A facade that renames
   (`pub use a::B as C`) is refused in a body: the token change would be neither a re-point a reader
   expects nor one `verify` excuses.
4. **The rewrite would not bind a name the same scope already binds.** Re-pointing a `use` onto a path
   whose name is already bound in the same scope is `E0252`, so it is refused naming both paths.

## The edits

A path in a **body** (a path in code rather than in a `use` item) is replaced by `defined_at`, and the
rest of the line is untouched.

A plain `use`: the written span becomes `defined_at`, and the visibility, an `as` alias and the `;` are
kept. When the rewrite would change the last segment and the import carried no alias, the old name is
kept with `as <old>` (`plain_path`).

A `use` **group** is rewritten by `group::split_or_reprefix`:

- **Rule P (prefix).** If every leaf agrees on what the group's common prefix becomes, the prefix is
  replaced in place: `use crate::config::{self, X};` → `use kernel::config::{self, X};`, and
  `use crate::{config::A, config::B};` → `use kernel::{config::A, config::B};`. This is the case
  `repointed_header_at` handles for a move, produced the same way.
- **Rule S (split).** Otherwise — the members disagree — each **lifted** member (one with a rewritten
  leaf) leaves the group and becomes its own statement `<visibility> use <new path>;`; the **kept**
  members stay in the original statement under the original prefix, **first**, and the lifted
  statements follow in member order, one per line, each with the original indentation.
  `use crate::{config::Limits, b::Thing};` → `use crate::{b::Thing};` plus `use kernel::config::Limits;`
  (rustfmt, which `apply` runs over every file it wrote, writes `use crate::b::Thing;`). A group with
  no kept member disappears into its lifted statements.
- A **nested** group member (`a::{x, y}`) is lifted whole when all its leaves share one new prefix, and
  flattened into the split otherwise: each leaf becomes its own statement, the kept leaves staying in the
  group.

The rule itself, `split_or_reprefix` and its helpers, lives in `crate_move/use_group.rs` (with its
refusals in `use_group/refusals.rs`), because `move_module_to_crate` and `move_cluster_to_crate` apply it
to the headers they move and to their callers' groups; this module calls it with a `Leaf` for each
surveyed path.

## Refusal classes

At plan read (`plan/codec/facade_imports_fields.rs`, library level), a line that carries any field other
than its anchor — `to`, `name`, `reexport`, `variant`, `type`, `expr`, `order`, `also`, `to_file`,
`with_private_deps`, `callee`, `canonical_paths` — is refused **by name** as one the operation cannot
honour, before the line is deserialized. (`to_type` is refused for every non-`retarget_impl` operation
by the generic retarget rule; `canonical_paths` is refused both here and by the generic rule.)

At `check` / `check --deep` / `apply` (text level, no server), every one a `plan is malformed:`: an
undeclared defining crate; a path spelled across whitespace or a comment; a rename in a body; a
rewrite that would bind a name twice; a `use` group that must split but carries an attribute or doc
comment directly above it; a nested group member whose leaves reach two crates; a range anchor that
covers no `mod` declaration; and a `use` this operation cannot read as one statement.

A plain `check` can examine a `symbol` anchor's file; a module anchor needs `--deep` (it must be
lowered), and the runner's own "anchors by item … run `check --deep`" finding covers it.

## `check --deep` output

Every rewrite is a note, printed by `check --deep` and by `apply` through `console::note`:

```
   note: repoint_facade_imports: 4 path(s) in 2 file(s) go through a facade of another crate
   note:   packages/app/src/a.rs:3: crate::config::Settings -> kernel::config::Settings
   note:   packages/app/src/a.rs:5: crate::config::Limits -> kernel::config::Limits (split out of a grouped `use`)
```

one line per surveyed path rewritten, in file and source order. Refusals are **findings** (non-zero);
the list is not — a survey is "expensive, not defective". Plain `check` prints findings only. The
forwarding is `Rehearsed.notes`, filled from `Resolution.notes`: `Rehearsal` carries every operation's
notes into the deep check, so a `move_item` or `reparent_module` deep check prints its own notes too.

## Idempotence

The rewritten path begins with a foreign crate name, so the walk returns it as written and
`defined_at == resolved`: a second run produces an empty edit and the note
`nothing in <file> goes through a facade of another crate` — a success, not an error.

## Limits

- **No facade is written, removed or edited.** The `pub use` that makes a path forward stays; a later
  `move_*` or a hand edit decides its fate.
- **No manifest edit.** A defining crate the package does not already depend on is a refusal, not a new
  dependency line.
- **No rename of anything.** A facade that renames is kept `as <old>` in a plain `use` and refused in a
  body.
- **A test crate's own facades.** In a file outside the library a `crate::` path is skipped, so a
  `pub use` the test or binary writes for itself is not followed.
- **A file a package elsewhere includes is not seen.** Only the packages below the file's own are asked
  whether they compile it (`crate_move::sharers`); the compile gate reports a crate another one lacks.
- **An interface's sources are not read.** A `pub use` inside a `//packages/x/api` is not followed.
- **Macro-generated items and paths inside a macro's arguments are not seen**, `#[path = "…"]` modules
  are not followed, and `pub(in …)` is not interpreted — all the survey's limits.
