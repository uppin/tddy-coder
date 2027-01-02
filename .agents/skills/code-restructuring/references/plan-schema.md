# Plan schema

A plan is JSONL. Line 1 is the header; every later line is one operation, applied in order.

```jsonl
{"v":1,"snapshot":{"<path>":"sha256:<digest>", …}}
{"op":"<name>","anchor":{…}, …}
```

Schema **v2** replaces the refusing snapshot with per-file hints, and is what a plan using `item` or
`items` anchors is written with:

```jsonl
{"v":2,"files":{"<path>":{"sha256":"sha256:<digest>"}, …}}
```

A v2 header never refuses a run: a file whose hash drifted, or which is gone, is reported on the progress
line and the plan runs, because an item anchor does not depend on the rest of the file. A v1 plan is read exactly as
before, including the `snapshot mismatch` refusal. `restructure snapshot` rewrites the header of
whichever version the plan has.

A plan whose first line is an operation has no header yet. `restructure snapshot` writes one from the
files the operations' anchors name — v2 when every anchor is an `item` or `items`, v1 when any is a
`range` or `symbol` — and every other reader refuses such a plan, naming `restructure snapshot` as the
remedy.

The plan is a **command log** that the executor reads through a plan store and writes back as it runs.
Every operation carries an `id` (`"id":"op-3"`, opaque): the store gives one to any operation loaded
without it and writes it into the file, two operations sharing an id are refused as malformed, and the
journal, the apply events and `--from` name operations by it. After each applied operation the store
rewrites the *pending* operations' anchors for the tree the operation left, and writes the plan back
(a temporary file and a rename). It never overwrites a plan whose file changed since it was loaded:
that is refused, naming the plan. Before writing it back the run journals a digest of the pending
anchors, and a `--resume`/`--from` checks the plan against it: a mismatch (a crash between the two, or
an anchor edited by hand) is refused as out of sync — run the remainder from a new plan file. A plan
written back is normalised: keys in the executor's order,
defaults omitted. Execution also appends to `.restructure/journal.jsonl` (the event log) and
checkpoints the coordinate ledger to `.restructure/ledger.json`.

### Transactional groups

An operation may carry `"group": "<name>"`. **Consecutive** operations sharing a name are one group:
`cargo check --all-targets` (in a Bazel workspace, `bazel build //<dir>/...`, as for every compile this
page names) runs once at the group's end, over the packages the group touched, instead of only at the end
of the run. A group that does not compile fails the run there, naming the group and the compiler's
errors, and the whole run is undone, the operations before the group included. Use a group when the operations break the build
between them and only compile together (a change followed by the edits that adapt to it). Members that are
not adjacent are refused as malformed, and so is any field an operation does not define (a misspelt
`group` would otherwise run ungrouped). `check --deep` reports one finding for a group with a refused
member. Ungrouped operations are judged once, by the end-of-run gate.

## Anchors

`symbol` and `range` anchors are expressed in the coordinates of the tree the plan runs on. Within a
run they are translated through the edits of the operations before them, and the executor writes the
translated anchors back to the plan after every operation — so a plan that has been partly applied
describes the tree as it now is, and a resume reads anchors that match it.

```jsonc
{"kind":"symbol","file":"src/shapes.ts","path":"scaleBox"}   // a bare name: the FIRST match in the file
{"kind":"range","file":"src/shapes.ts",
 "start":{"line":412,"col":5},"end":{"line":468,"col":6}}     // one-based line and column
```

### Item anchors (Rust)

An `item` anchor names the item by a crate-rooted path, and a range **relative to that item**. The
path resolves through rust-analyzer's document outline at run open; the absolute position is a hint
for readers and is never read.

```jsonc
{"kind":"item",
 "item":"tddy_core::workflow::Stack::new",   // crate, module path, item, member
 "file":"packages/tddy-core/src/workflow/stack.rs",
 "start":{"line":4,"col":9},"end":{"line":14,"col":11},  // line 1 = the item's first line (attributes,
                                                          // doc comments and attached comments included);
                                                          // omit both for "the item itself, at its name"
 "fingerprint":"sha256:…",                   // the item's whole lines when the anchor was written
 "hint":{"line":188,"col":9}}                // absolute, orientation only
{"kind":"items","file":"src/lib.rs",         // a run of sibling items, for extract_module and move_item;
                                             // one `mod` declaration, for reparent_module
 "items":["c::m::A","c::m::B"],"fingerprints":["sha256:…","sha256:…"]}
```

Do not write these by hand: `restructure anchors <file> --at L:C-L:C` and `--items A,B` emit them.

- The crate is the manifest `package.name` with `-` read as `_`; the module path is the file's place
  under `src/` (`lib.rs`/`main.rs` are the root, `a.rs` and `a/mod.rs` are `a`). A path whose crate or
  module prefix does not match `file` is refused, and an item the file does not declare is refused —
  nothing searches another file.
- A member of a trait impl is addressed with the trait when its name is shared:
  `c::m::<Stack as Display>::fmt`. A bare `c::m::Stack::fmt` that two impls define is refused.
- An inherent `impl` block is itself an item, spelled `<Type>` (no ` as `): `c::m::<Stack>` — the
  whole block, attributes and doc comments included. A generic type is written as the block writes it
  (`c::m::<Wrapper<T>>`). With several inherent impls of one type, a bare `<Stack>` is refused as
  ambiguous and `<Stack>#2` picks the second in source order (1-based; a number past the last is
  refused saying how many exist). `<Stack>` never matches a trait impl of `Stack`. This is what lets
  `items` name `struct Stack; impl Stack { … }; fn helper()` as one run:
  `restructure anchors <file> --items Stack,'<Stack>',helper` (quote the `<`; a name is bare or
  module-qualified, and commas inside `<…>` belong to the type: `<Pair<A, B>>`). `anchors --at`
  inside an impl but outside its members emits the block's `<Type>` anchor; inside a member it still
  emits the member. An `items` run cannot split an impl: the engine's impl-seam refusals stand.
- A relative range reaching outside its item is `plan is malformed`; an item whose text no longer
  matches `fingerprint` is refused naming the item. `items` must be contiguous: only blank lines may
  separate them.
- Item anchors are resolved once, **at run open**, against the tree the run starts on. A run whose
  journal already completed operations (a `--resume` or `--from` over a partly applied plan) no
  longer has that tree and is refused when the plan anchors by item. A deep `check` resolves them; a
  plain `check` cannot, so it reports each item-anchored operation as a finding rather than passing it.
- Rust only. An item anchor in a file no backend can resolve items for is refused by name.

## Operations

| `op` | Anchor | Fields | TypeScript | Rust |
|---|---|---|---|---|
| `extract_method` | range | `name`, `variant` = `inner` \| `module` | ✅ | ✅ |
| `extract_variable` | range | `name` | ✅ | ✅ |
| `extract_type` | range | `name`, `variant` = `alias` \| `interface` | ✅ | — |
| `extract_class` | range over whole members | `name`, `to` | ⚠️ | — |
| `move_symbol` | symbol | `to`, `with_private_deps` | ✅ | — |
| `move_file` | symbol | `to` | ✅ | — |
| `rename_symbol` | symbol, range or item | `name` | ✅ | ✅ |
| `extract_module` | range over a selection of items | `name`, `reexport` = `glob` \| `named` \| `none`, `to_file` | — | ✅ |
| `extract_module_to_file` | range at the `mod` keyword | — | — | ✅ |
| `move_module_to_crate` | symbol | `to`, `name` (creates the crate at `to`), `reexport` = `glob` \| `none` | — | ✅ |
| `move_cluster_to_crate` | symbol (first member) | `also` (the other members' anchors), `to`, `name` (creates the crate at `to`), `reexport` | — | ✅ |
| `move_test_binary_to_crate` | the test binary's path | `to` | — | ✅ |
| `move_item` | `items` anchor (or one `item` anchor) over whole module-level items of one file | `to` (the destination module; with `name`, its parent), `name` (creates the destination), `reexport` = `glob` \| `named` \| `none` \| `outside` | — | ✅ |
| `reparent_module` | `items` anchor on the module's `mod` declaration | `to` (the new parent), `reexport` = `glob` \| `none` \| `outside` | — | ✅ |
| `retarget_impl` | `item` anchor on `<Type>` (or `<Type>#N`), or `items`/`item` on members `c::m::Type::member` of one inherent `impl` | `to_type` (the new self type); `variant` = `leave_delegator` with `expr` (the receiver the delegators forward through) | — | ✅ |
| `move_impl_members` | `items` anchor on members `c::m::Type::member` of one inherent `impl`, contiguous (or one `item` on a single member) | `to` (the destination module; with `name`, its parent), `name` (creates the destination) | — | ✅ |
| `read_fields_through` | `range`, or `item` with a relative range, inside a method with a `self` receiver | `name` (the new binding), `expr` (its value; `self`, `&*self` or `&mut *self` select self mode) | — | ✅ |
| `extract_trait` | range at the `impl` keyword | `name` | — | ✅ |
| `inline_method` | symbol | — | — | ✅ |
| `remove_unused_param` | symbol or item (the function) | `name` (the parameter) | — | ✅ |
| `convert_tuple_return_to_struct` | symbol or item (the function) | `name` (the new struct) | — | ✅ |
| `change_param_type` | symbol or item (the function) | `name` (the parameter), `type` | — | ✅ |
| `add_param` | symbol or item (the function) | `name`, `type`, `variant` = `first` \| `last` \| `after:<param>` | — | ✅ |
| `reorder_params` | symbol or item (the function) | `order` (every parameter name, once) | — | ✅ |
| `change_return_type` | symbol or item (the function) | `type`, or `variant` = `wrap_result` \| `wrap_option` \| `unwrap` | — | ✅ |
| `add_call_arg` | item + relative range over one call | `expr`, `variant` = `first` \| `last` \| one-based index | — | ✅ |
| `remove_call_arg` | same | `variant` = `first` \| `last` \| one-based index | — | ✅ |
| `change_call_arg` | same | `variant` = position, `expr` | — | ✅ |
| `reorder_call_args` | same | `order` (every argument position, once) | — | ✅ |
| `repoint_call` | `item` + relative range over one call (single form), or `item` on a method with no range (bulk form) | `callee` (the new callee, or a `$receiver<hops>.<method>` template) | — | ✅ |
| `repoint_facade_imports` | `symbol` (one file) or `items`/`item` on a `mod` declaration (the module's files) | — | — | ✅ |
| `organize_imports` | symbol | — | ✅ | — |
| `add_missing_imports` | symbol | — | ✅ | — |

Every operation but two groups is backed by a real assist in the engine that claims it: `extract_class` (below) and the signature and call-site operations (see **Signature and call-site operations**). Where a cell is
empty the engine has no equivalent, and the executor refuses the operation rather than approximating
it. The ⚠️ marks `extract_class` — see **`extract_class` is hand-written** below.

A cross-crate move (`move_module_to_crate`, `move_cluster_to_crate`) widens to `pub` each declaration of the moved
files that code left behind still reaches, and reports every widening as a `visibility:` line in `apply` and
`check --deep`; it carries no plan field for it.

`to` may be a crate's interface, `packages/x/api`: a directory with a `BUILD.bazel` and no `Cargo.toml`.
The module then sits beside its `mod.rs`, and must name nothing of the crate it leaves but `crate::api::…`.
To create one that is not there, add `name`: the package of `packages/x` with `-api` after it.

The anchor may name a module of an interface, `packages/x/api/spawner.rs`, and move it to a crate or to
another interface. `packages/x/Cargo.toml` must have a line for each registry crate it names: an interface's
build file has no versions to copy.

`name` on `move_module_to_crate` and `move_cluster_to_crate` is the `[package] name` of a crate the move
creates at `to`; a later operation of the plan moves into it without `name`. The skeleton is `[package]` with
the name and the origin's `version` and `edition` lines verbatim, an empty `src/lib.rs`, a root `members`
entry, and the crate in the lists the root `BUILD.bazel` keeps. Its row in
`tools/flat-dependencies/crates.json` is yours to write: the class is a decision. Refused, naming the path and writing nothing: `name` on `move_test_binary_to_crate`; a name that is not
a Cargo package name (letters, digits, `-`, `_`; no leading digit or `-`; not `test`); two operations
creating the same `to`; `to` already a crate, or a directory that is not empty; an extern name the origin or
a listed `members` entry already has; a root `Cargo.toml` with no `members` array. A move without `name`
into a missing crate is refused, and says `name` creates it.

`variant` selects between actions the engine offers for the same operation. Omitting it keeps the
behaviour an operation had before the field existed (`inner`, `alias`), and a name the operation does
not define is refused rather than ignored.

### Signature and call-site operations

The eight operations from `change_param_type` to `reorder_call_args` change a function's signature
and, one call at a time, its callers. The signature operations edit **only the declaration**; there
is no fan-out, so every caller is its own call-site operation. A change that breaks callers is
written as a `group` (see Transactional groups above): the signature operation plus one call-site operation
per caller, judged by the compiler once at the group's end.

```jsonl
{"op":"change_param_type","group":"retype","anchor":{"kind":"item","item":"ledger::pricing::label","file":"src/pricing.rs"},"name":"count","type":"&str"}
{"op":"change_call_arg","group":"retype","anchor":{"kind":"item","item":"ledger::checkout::basket","file":"src/checkout.rs","start":{"line":2,"col":5},"end":{"line":2,"col":17}},"variant":"1","expr":"\"3\""}
```

- **Fields.** `type` (a Rust type), `expr` (a call argument) and `order` are the only fields that
  carry anything but a name. `type` and `expr` are each parsed with `syn` as **exactly one** `Type` /
  `Expr`: two of them, trailing text, or an `expr` carrying a statement anywhere inside it (a block, a
  closure body) is refused as malformed. `text`, `code` and `content` are still refused. `order` is
  parameter names for `reorder_params` and one-based argument positions for `reorder_call_args`; it
  must name every entry once, and a missing or repeated one is refused naming it.
- **Positions.** `variant` on a call-site operation is `first`, `last` or a one-based index; on
  `add_param` it is `first` (after any receiver), `last` or `after:<param>`.
- **Call-site anchor.** An **item anchor on the function containing the call, with a range relative to
  that item over exactly one call expression** (`callee(args)` or `receiver.method(args)`). A call-site
  operation without that range is refused when the plan is read; a range that is not one call, or
  whose argument count `syn` and the scan disagree on, is refused naming the text.
- **`change_return_type`** takes exactly one of `type` and `variant`. `type` rewrites the `-> …` in
  the declaration (or adds it to a function with none) and leaves the body and callers alone. `variant`
  asks rust-analyzer's own assist (`wrap_result`, `wrap_option`, `unwrap`): the declaration and the
  function's own returns are rewritten, callers are not. `wrap_result` leaves the error type open
  (`_`), so pair it with a `type` operation in the same group to name it. `unwrap` is refused unless
  the function returns a `Result` or an `Option`.
- **Refusals.** A field an operation cannot honour (`type` on `rename_symbol`, `expr` on a signature
  operation, …) is refused rather than ignored; a missing `name`, `type`, `variant`, `expr` or `order`
  is refused before any server starts; so is an unknown `add_param` or `change_return_type` `variant`.
  A `name` that is not a parameter of the function, an `add_param` of a parameter that exists, an
  `after:` naming none, and a position past the call's arguments are refused naming it.
- **A parameter is renamed through `rename_symbol` with a range anchor on its name**, since
  rust-analyzer's outline does not list parameters and no symbol anchor names one:

  ```jsonl
  {"op":"rename_symbol","anchor":{"kind":"range","file":"src/spawn.rs","start":{"line":364,"col":29},"end":{"line":364,"col":40}},"name":"binary"}
  ```

### Same-crate moves (`move_item` and `reparent_module`)

Neither operation leaves its crate: `to` is a module path rooted at the package name (`-` read as `_`)
of the package that owns the anchor's file, and a path in another crate is refused (a move between
crates is `move_module_to_crate`). rust-analyzer has no assist for either, so the engine writes them,
informed by the server: where an item is comes from the document outline, who names it from
`textDocument/references`. The moved text is copied by byte range, so doc comments, attributes and
ordinary comments arrive as they were.

```jsonl
{"op":"move_item","anchor":{"kind":"items","file":"src/a.rs","items":["app::a::check","app::a::pair"],"fingerprints":["sha256:…","sha256:…"]},"to":"app::answers","reexport":"none"}
{"op":"move_item","anchor":{"kind":"items","file":"src/a.rs","items":["app::a::check"],"fingerprints":["sha256:…"]},"name":"answers","to":"app","reexport":"outside"}
{"op":"reparent_module","anchor":{"kind":"items","file":"src/host.rs","items":["app::host::attachments"],"fingerprints":["sha256:…"]},"to":"app::split","reexport":"outside"}
```

| | `move_item` | `reparent_module` |
|---|---|---|
| Anchor | `items` (or a single `item` on a name), one file, whole module-level items, contiguous. A range or symbol anchor is refused as malformed. A member of an `impl` cannot move alone | an `items` anchor on the module's **`mod` declaration** in its old parent, emitted by `restructure anchors <old parent's file> --items <module>`; one module per operation |
| `to` | the destination module, which must exist. With `name`: its **parent** | the new parent, which must exist and have a file of its own (an inline new parent is refused) |
| `name` | creates a new, empty module `name` in `to` before the items arrive: `<parent dir>/<name>.rs`, declared with the narrowest visibility the callers and the facade need. The parent may be a `<parent>.rs`, a `<parent>/mod.rs` or the crate root | refused: `reparent_module` creates nothing |
| `reexport` | `glob` leaves `pub use <destination>::*;` where the items were; `named` leaves one grouped `pub use` per visibility naming the moved items; neither re-points a caller. `none` or absent **re-points every caller** found by the server. `outside`: see below | `glob` leaves `pub use <new parent>::<module>;` (at the module's old visibility) in the old parent and re-points nothing; `none` or absent re-points every caller; `named` is refused, because a module has no items of its own to list. `outside`: see below |
| `canonical_paths` | `true` spells a `crate::`-headed path in the moved text as the path that **defines** what it names, and names every path rewritten or left in the run's notes; off by default (absent means the moved text travels as written) | refused: `reparent_module` carries whole files and runs no moved-text pass |

**`none` means a different thing here than in `extract_module`.** There it refuses when another file
names the items; a move exists to give them a new home with their callers following, so here it
re-points them.

**`reexport: outside`** (both operations) re-points the callers **inside the library crate that holds
the moved code**, as `none` does, and leaves a facade only for what something **outside** that crate
reaches, written as `named` writes it (for a module: the one `pub use` line). A caller counts as outside
when it is in another package, or in the same package outside the library: its `tests/`, `examples/`
and `benches/`, and `src/main.rs` or `src/bin/**` of a package that also has a `src/lib.rs`. Outside
callers are never edited, so the path they use keeps resolving through the facade. Nothing outside
reaching an item leaves no facade, and an item that was `pub` loses its old public path then. Only
the default target layout is read: a custom `[lib] path` or `[[bin]] path` in the manifest is not, and
such a package is misjudged. `outside` on any other operation is refused as malformed.

**Refused before a server starts** (`check` reports them too, with no index): `to` missing; `move_item`
destination that does not exist, a name the destination already declares (`E0428`), a destination that is
the items' own module, and with `name` a parent that does not exist or already declares `name`;
`reparent_module` destination that does not exist, a name the new parent declares, a destination inside
the module being moved, a module declared inline (`mod x { … }`, with no file to move), `#[path]` on the
declaration or on any `mod` in the moved tree, a declaration that shares its line with other code, and a
target file that already exists. `also` and `to_file` are refused on both.

**Refused when the move is resolved** (`check --deep` and `apply`): an anchor that covers no module-level item or cuts one in half; a
range inside an `impl` (move the `impl` block itself); a module among the moved items (that is
`reparent_module`); a moved name written inside a nested `use` group, or an import this reading cannot
parse (write one `use` per path); a declaration whose keyword is on a line above its name; an inline
destination written on one line (`mod answers {}`).

**Widening is not a refusal.** A private item the moved code reaches is widened where it stays, and a
moved private item its callers need is widened where it lands, only as far as they need and with
each change reported. What it does not widen: a private **field or method** of a type split by the move,
and the private items of a `reparent_module`d tree and of its old ancestors. Those end the run at the
compile gate (`E0616`, `E0624`, `E0603`), loudly, and the run is undone.

**Imports.** The source module's top-level `use` items are copied to the destination (a head written
from the crate root, anything the destination already binds left out, a module the destination cannot
see dropped or its declaration widened), and a trait import has no name in the moved text, so the copy
is whole. A **complete** run's tidy removes the unused ones; a run stopped early with `--stop-after`
leaves them as `unused_imports` warnings, and says so in its notes.

**What a caller keeps.** A caller that reached the item through `use crate::old;` and wrote
`old::f(…)` keeps that shape: the destination's last segment is imported (`use crate::new;`) and the
call is rewritten to `new::f(…)`, with the old `use` left for the tidy to prune when nothing else
needs it. Every other qualifier form (`crate::…`, `super::…`, `self::…`, two or more segments) is
written as the full destination path, as before. When the destination's last segment is already taken
in the caller's scope by a module or item of its own, the call keeps the full path and the run says
why in its notes.

**`canonical_paths`** (optional, `move_item` only, off by default) spells a `crate::`-headed path in
the moved text as the path that **defines** what it names: a `crate::config::Settings` that goes
through `pub use kernel::config;` reads `kernel::config::Settings`, so the module can later leave its
crate. A path whose defining module is not `pub` is left as written — it cannot be spelled from
outside its crate — and so is a path inside a `use` item (splitting a grouped `use` is a separate
concern). Every path the pass met, rewritten or left, is named in the run's notes. The field is
refused on any operation other than `move_item`, and off, a plan keeps its result byte for byte.

**Intra-doc links follow the item.** A `` [`crate::old::f`] `` link in a `///` or `//!` line is
respelled to the item's new path after a `move_item` or a `reparent_module`; a link to a moved
module's item (`` [`crate::host::attachments::materialize`] ``) follows the module's new parent.
Prose and fenced code blocks are left alone, and a `self::`/`super::` or bare link is left as written.

`reparent_module` moves the module's file and every file its `mod` declarations lead to with `git mv`
(`<parent>.rs` and `<parent>/mod.rs` forms on both ends), moves the `mod` declaration with its
attributes and respells its visibility only as far as the callers need, re-points every path that named
the module, and rebases the relative paths inside the moved files (`super::x`, `use super::*;`) so
they reach what they reached. Files in the module's directory that no declaration reaches stay behind,
and the directories the move empties stay on disk.

### `move_impl_members`

```jsonl
{"op":"move_impl_members","anchor":{"kind":"items","file":"src/host.rs","items":["app::host::Host::put","app::host::Host::last"],"fingerprints":["sha256:…","sha256:…"]},"to":"app::roster"}
{"op":"move_impl_members","anchor":{"kind":"items","file":"src/backends/rust.rs","items":["app::backends::rust::Backend::start","app::backends::rust::Backend::request"],"fingerprints":["sha256:…","sha256:…"]},"name":"transport","to":"app::backends::rust"}
```

| Field | Meaning |
|---|---|
| `anchor` | An `items` anchor on members `c::m::Type::member` of **one inherent** `impl`, contiguous, or one `item` anchor on a single member. A `range` or `symbol` anchor, an `item` anchor on `<Type>` (that is `move_item`) and `<T as Trait>::m` are refused |
| `to` | Required: the destination module, rooted at the package name, in the **same crate**. With `name`, its parent |
| `name` | Creates the module `name` in `to` before the members land |

Every other field (`reexport`, `canonical_paths`, `to_type`, `to_file`, `also`, `variant`, `expr`, `callee`,
`type`, `order`, `with_private_deps`) is refused before a server starts. The members are cut byte for byte and
join the destination's one token-equal inherent `impl`, or open a new block; the origin block is removed when
the run empties it. Imports the moved text needs are written in the destination, and each private item the
split puts out of reach is widened as little as it needs and reported. No caller is edited. Refused by
`check --deep` and `apply`: members in two blocks, a cut member, a trait-impl member, a non-member item in the
run, and a name the destination binds to a different item.

### `retarget_impl`

```jsonl
{"op":"retarget_impl","anchor":{"kind":"items","file":"src/host.rs","items":["app::host::Host::put","app::host::Host::last"],"fingerprints":["sha256:…","sha256:…"]},"to_type":"app::roster::Roster"}
{"op":"retarget_impl","anchor":{"kind":"item","item":"app::host::<Host>","file":"src/host.rs","fingerprint":"sha256:…"},"to_type":"app::roster::Roster"}
{"op":"retarget_impl","anchor":{"kind":"items","file":"src/host.rs","items":["app::host::Host::get","app::host::Host::put"],"fingerprints":["sha256:…","sha256:…"]},"to_type":"app::roster::Roster","variant":"leave_delegator","expr":"self.roster"}
```

| Field | Meaning |
|---|---|
| `anchor` | **Whole block**: one `item` anchor on `<Type>` (or `<Type>#N`, the Nth in source order), no relative range. **Member run**: one `items` anchor whose items are members `c::m::Type::member` of **one** inherent `impl` and contiguous (only blank lines between), or one `item` anchor on a single member. A `range` or `symbol` anchor, or an `item` anchor with a relative range, is refused |
| `variant`, `expr` | Together or not at all (`plan is malformed:` otherwise). `variant: "leave_delegator"` leaves a forwarding method in each moved method's slot of the old block, and `expr` reaches the new type from `self` |
| `to_type` | The new self type: an item path rooted at the package name (`-` read as `_`) with optional generic arguments on the last segment — `app::roster::Roster`, `app::roster::Pair<T>`. Exactly one `syn::Type`, and a path type (no `&`, `dyn`, tuple, array, `impl`). The engine writes `crate::…` in the `use` it adds and the bare last segment (generics as written) in the header |

The members, their attributes and comments are byte ranges of the source; the engine authors only the
header's self type, the repeated `impl` headers and one `use`. A proper subset of the block becomes up
to three blocks **in place, in source order** (`[Old: P] [New: M] [Old: A]`, an empty piece omitted),
so the free-standing comments before the run stay with the preceding block and the comments attached to
the run's first member travel with it. Paths written `Old::` to a **moved** member are re-pointed to
`New::`; a member that stayed, a method call (`self.m()`) and a bare `Old` in type position are left as
written. The generic parameter list and `where` clause are kept.

**Refused before a server starts** (`plan is malformed:`, from the plan alone): `to_type` missing, not
one path type, or on another operation; a wrong anchor kind; a trait impl (`<Old as Trait>`); `to`,
`name` or `with_private_deps`; a `to_type` in another package; and a `to_type` whose module declares no
such type.

**Refused by `check --deep` and `apply` before anything is written** (`this seam cannot be cut here:`):
an anchor whose members sit in two `impl` blocks (S1); a member cut in half (S2); `to_type` that is the
type the block already is (S3); a moved member that reads a field the new type lacks (S4, one refusal
naming every member/field pair); a declaration whose fields cannot be read (S5); and a `use` that would
clash with a name the file already binds (S6).

**The delegator.** Each moved member's slot in the old block holds a forwarding method, and `impl New { … }`
with the moved members follows the old block. A delegator copies the member's signature and outer
attributes (not the doc comment) and its body is `<expr>.<name>(<argument names>)`, `.await`ed for an
`async fn`, or `New::<name>(…)` for a member with no receiver. A parameter written as a pattern, an
associated const or type, and a `const fn` are refused (S7, all listed, before anything is written). A
delegator nothing in the workspace calls is written and noted.

**Not done.** Without a delegator, callers of a moved member are not re-pointed — pair the operation with
`repoint_call` in one `group`, or accept the `E0599` the compile gate names. Fields are refused, not
rewritten (see `read_fields_through`). The block stays in its file (run `move_item` over `<New>`
afterwards to move it). See
[`docs/retarget-impl.md`](../../../../packages/tddy-code-restructuring/docs/retarget-impl.md).

### `read_fields_through`

```jsonl
{"op":"read_fields_through","anchor":{"kind":"range","file":"src/svc.rs","start":{"line":375,"col":9},"end":{"line":392,"col":15}},"name":"state","expr":"self.agent_roster_state()"}
{"op":"read_fields_through","anchor":{"kind":"range","file":"src/backend.rs","start":{"line":9,"col":9},"end":{"line":69,"col":10}},"name":"backend","expr":"self"}
```

| Field | Meaning |
|---|---|
| `anchor` | A `range`, or an `item` anchor with a relative range. A `symbol` anchor, an `items` anchor, or an `item` anchor with no range is refused |
| `name` | The new binding: one identifier, not `self`, not a keyword |
| `expr` | One expression, the `let`'s initialiser. `self`, `&*self` or `&mut *self` select **self mode**; anything else selects **field mode** |

It inserts `let <name> = <expr>;` at the range's start and rebinds `self` in the range to `<name>`.
**Field mode:** only `self.<field>` reads are rewritten; each field is checked against the view's type
(from the server's answers on a trial text), a `&` the view already provides is dropped, and a method
call or bare `self` is refused. **Self mode:** every `self` is rewritten, method calls included, and
every `Self` becomes the enclosing `impl`'s self type. Comments and strings are untouched. It composes
with `extract_method` over the same lines in one `group`: the range names no `self` and is
extracted as a free function.

**Refused** (`plan is malformed:`, from the plan alone): `name` or `expr` missing, `name` not one
identifier other than `self`, a wrong anchor kind, and any field the operation does not define (`to`,
`to_type`, `variant`, `callee`, `type`, `order`, `reexport`, `also`, `to_file`, `canonical_paths`,
`with_private_deps`). **Refused before anything is written** (`this seam cannot be cut here:`): a range
that does not start at a statement, a range that names no `self`, a method call or bare `self` in field
mode, a `name` the enclosing function already writes; and, from `check --deep` and `apply`, a range in
no method with a `self` receiver, a field the view lacks, and a field whose type differs from the
host's by more than one reference. The first four are also reported by a plain `check`.

**Not done.** It writes no state type, builder or function. A borrow conflict or a `!Send` borrow
across `.await` is left to the compile gate. In field mode `Self` is not rewritten; in self mode a
generic `impl`'s `Self::X` is written `W<T>::X`, which the compile gate refuses. See
[`docs/read-fields-through.md`](../../../../packages/tddy-code-restructuring/docs/read-fields-through.md).
`verify --rebind NAME` declares the rebind.

### `repoint_call`

```jsonl
{"op":"repoint_call","anchor":{"kind":"item","item":"app::host::Host::roster_work","file":"src/host.rs","start":{"line":3,"col":9},"end":{"line":3,"col":38},"fingerprint":"sha256:…"},"callee":"self.peer_routing.common_room_slot"}
{"op":"repoint_call","group":"retarget","anchor":{"kind":"item","item":"app::host::Host::common_room_slot","file":"src/host.rs","fingerprint":"sha256:…"},"callee":"$receiver.agent_roster().common_room_slot"}
```

| Field | Meaning |
|---|---|
| `anchor` | **Single form**: one `item` anchor with a relative range over **exactly one call** (`callee(args)` or `receiver.method(args)`) — the anchor the argument operations take. **Bulk form**: one `item` anchor on a **method** (an associated function with a `self` receiver) with **neither** `start` nor `end`; it lowers to a zero-width range at the name |
| `callee` | Single form: the complete new callee, one path or field/method chain (`self.peer.f`, `a::b::f::<T>`, `<Host as Tr>::f`), with no `$receiver`. Bulk form: a template `$receiver` + one or more hops + `.` + the method's own name (`$receiver.agent_roster().slot`) |

The form is read from the anchor's shape; there is no `variant`, and `callee` is required. The single
form replaces everything before the argument list's `(` — the original callee, including a turbofish —
and leaves the arguments byte for byte. The bulk form **inserts** the template's hops after the
receiver of every call of the method the server knows, in every package, so nested and chained calls
compose without overlapping edits.

**Refused before a server starts** (`plan is malformed:`, from the plan alone): `callee` missing, not
one chain, or on another operation; `$receiver` in a single form, or missing, repeated or not leftmost
in a bulk form; a bulk template that does not end in the method's own name; a single anchor without a
range or a bulk anchor with one; a `variant`, `name`, `to`, `reexport`, `type`, `expr`, `order`,
`also`, `to_file` or `with_private_deps`; and a `symbol` or `items` anchor.

**Refused by `check`/`check --deep`/`apply` before anything is written** (`this seam cannot be cut
here:`): a range that is not exactly one call; an old callee that contains a call (its arguments would
be lost); a method-call turbofish a field-chain callee cannot restate; a callee equal to the current
one; a bulk anchor that is not a method; and, listed all at once, every reference the bulk form cannot
re-point (a path call, a function pointer, an import).

**Not done.** No argument is added, removed or reordered (compose with `add_call_arg` and its
siblings); no method is renamed (`rename_symbol`); a reference inside a comment is left alone and
counted in the note; a method nothing calls is a no-op with a note. `self.<field>` -> `state.<field>`
is a **field** read and stays the separate open capability. See
[`docs/repoint-call.md`](../../../../packages/tddy-code-restructuring/docs/repoint-call.md).

### `repoint_facade_imports`

```jsonl
{"op":"repoint_facade_imports","anchor":{"kind":"symbol","file":"packages/app/src/a.rs","path":"a"}}
{"op":"repoint_facade_imports","anchor":{"kind":"items","file":"packages/app/src/connection_service.rs","items":["app::connection_service::agent_roster"],"fingerprints":["sha256:…"]}}
```

| Field | Meaning |
|---|---|
| `anchor` | A `symbol` anchor names **one file** (`path` is informational, as for `move_module_to_crate`), one under `tests/`, `examples/` or `benches/` included. An `items`/`item` anchor on a module's **`mod` declaration** names **the module's files** (inline modules followed) |

The line carries **only its anchor**: every other field (`to`, `name`, `reexport`, `variant`, `type`,
`expr`, `order`, `also`, `to_file`, `with_private_deps`, `callee`, `canonical_paths`) is refused as one
the operation cannot honour, before the line is deserialized.

Every path of the anchor's file(s) that a `pub use` leads from one crate into another is re-pointed to
the crate where the item is **defined** — `crate::config::Settings` where `lib.rs` holds
`pub use kernel::config;`, and `mid::config::Settings` where the dependency `mid` holds it, both read
`kernel::config::Settings` — in `use` items at any depth (groups included) and in bodies. Comments, strings and the file's own paths are left alone. A
group whose members agree on the new prefix has its prefix replaced in place; a group whose members
need different qualifiers is split (the members that stay keep the group, then one `use` per lifted
member). `check --deep` lists every path it would rewrite as `file:line: written -> defined`; a second
run rewrites nothing and says so. Text-only: no server is asked anything.

**Refused, naming the path, the file and the line, with nothing written** (`plan is malformed:`): a
defining crate neither the package's manifest nor its `BUILD.bazel` declares; a path spelled across whitespace or a comment;
a facade that renames an item used in a body; a rewrite that would bind a name the scope already binds;
a group that must split but carries an attribute or doc comment above it; a nested group member whose
leaves reach two crates; a range anchor that covers no `mod` declaration. For the first four, a path
through another crate's `pub use` is left as written with a note, because it still resolves. See
[`docs/repoint-facade.md`](../../../../packages/tddy-code-restructuring/docs/repoint-facade.md).

### Notes that matter when planning

- **`move_symbol` carries private-only dependencies with the symbol.** TypeScript always does this;
  `with_private_deps: false` is refused rather than silently ignored.
- **Items move between modules of one crate with `move_item`, and a module moves under another parent
  with `reparent_module`** (see [Same-crate moves](#same-crate-moves-move_item-and-reparent_module)).
  `move_symbol` and `move_file` are TypeScript's and have no Rust meaning. To cut a new module out of
  a file, group the items with `extract_module` (with `to_file` it gets its file too); a plan that
  gathers items from several files into a new module starts with a `move_item` that carries `name`.
  Outside `to_file`, a separate `extract_module_to_file` takes a caret on the `mod` keyword.
- **A mutually-referencing set moves with `move_cluster_to_crate`, not with several
  `move_module_to_crate` ops.** `anchor` is the first member and `also` carries the rest, as anchors
  of the same shape. The whole set resolves into **one** edit, so the tree is never half-moved — and
  that is not a nicety: moved one at a time, each module's reference to a sibling still in the origin
  makes the destination depend on the crate it left, and the operation refuses. No ordering fixes a
  cycle, which is why layering a plan by dependency depth cannot substitute.

  A path reaching a **co-moving** member keeps `crate::` — the destination *is* `crate` for a file
  that has arrived in it, and naming the destination crate there is `E0433` plus a self-dependency.
  A path reaching a module **staying behind** is re-pointed at the origin, exactly as a single move
  does. A set of one is refused: that is `move_module_to_crate`.

  **A moved module carries the directory of its children** (`a.rs` with `a/b.rs`, `a/c/mod.rs`, children
  of an inline `mod i { mod d; }`), each to the same place under the destination, so the plan does not
  name them. A member of `also` that is a child of another member is folded into it, not refused. A
  `pub(crate)`, `pub(super)`, `pub(in …)` or private `mod` line is read like a `pub` one, and the facade
  `reexport: glob` leaves has the same visibility. A restricted child that code outside the moved tree
  reaches by its own path is refused by `check --deep` and `apply`.

  **A sibling `#[cfg(test)] mod t;` follows when it tests only moved code.** One declared at the top
  level of the file that declares a member, when that file stays, moves beside the member it names
  first (file, declaration with its doc comments, `[dev-dependencies]`) if every path of it that names
  the origin reaches the moving set. One that also names code staying behind, is placed with `#[path]`
  or has an item named from another file stays, and the resolution's notes say why. No plan field
  controls it.

  A plain `check` names a **partial** set statically and with no index, which is the refusal that
  used to be discovered only at `apply`. The finding is about a *moved* module whose header still
  names a module staying behind: that makes the destination depend on the crate it left. The crate
  it left names the destination back through the facade, or, with `reexport: none`, from each
  caller `apply` re-points, so the two edges form a cycle. It reads the header with the same
  re-export resolution `apply` uses, so a path the origin only re-exports from another crate is
  not an edge. A module **staying behind** that names the moved one is **not** a finding. A facade
  keeps its `crate::…` path resolving, and without a facade `apply` re-points it, so it compiles
  either way.

  **Staying behind is read at each operation's point in the plan**, because `apply` runs one
  operation at a time. A module moved by the same operation, or by an **earlier** one, has already
  left the origin, so naming it is fine. A module moved by a **later** operation is still there when
  this one runs. So a whole mutually-referencing set written as one `move_module_to_crate` per
  member is reported at its first operation, naming the later operation that moves the sibling and
  `move_cluster_to_crate` as the remedy. The same set as one `move_cluster_to_crate` reports
  nothing. Order still matters for a one-way reference: moving a module after what it names is
  clean, and moving it before is the finding.
- **A test binary moves with `move_test_binary_to_crate`, never with `move_module_to_crate`.** The
  anchor is `<crate>/tests/<name>.rs` and `to` is the destination crate's directory. `reexport` is
  refused — nothing can reference a test binary, so a facade would keep nothing resolving — and
  there is no origin edit at all, because cargo auto-discovers `tests/*.rs` and the crate the test
  left never named it. The destination gains `[dev-dependencies]`, not `[dependencies]`.

  Every path in the moved file that opens with the origin's extern name is re-pointed, bodies
  included, and each is resolved to the crate that **defines** what it reaches rather than to the
  first crate that re-exports it. `crate::`, `super::` and the file's own `mod` names are left
  alone: a test binary already is its own crate root, so they mean the same thing in the
  destination. A grouped `use` (`use origin::{a, b};`) is split where its members come from different
  crates; a glob of the origin (`origin::*`) is refused — name the paths the test uses. String literals are never rewritten, so a `CARGO_MANIFEST_DIR`-relative path to
  a sibling crate's source is a hand edit after the move. A module file the test declares
  (`mod support;`) stays in the origin, and the moved test reads it through `#[path]`; the crates it
  names become dev-dependencies of the destination. In a Bazel workspace, run `//:crates_repin` after a
  move that changes a manifest. Put suites that go together in one plan: they share one compile check
  before and one after. `tests/common/mod.rs` is not a test binary
  and is refused as an anchor; it is a module of whichever binaries declare it.

- **`to_file: true` does both steps in one operation, and is the way to do this.** `extract_module`
  groups the items and gives the module its file without ever naming the intermediate `mod` keyword, so
  the constraint below does not arise. The parent's edit is measured against what was on disk, so one
  journal entry describes the whole operation and the ledger still sees a single edit. A plan written
  before the field existed produces a byte-identical tree, and an operation that cannot honour it is
  refused rather than having it ignored. The four-plan recipe becomes two plans, and two cold indexes
  instead of four.
- **Without `to_file`, those two steps need two plans, not two lines of one plan** — but *only* those
  two. The `mod` keyword the second step aims at is text no original coordinate maps to, so the ledger
  correctly reports the anchor as inside removed text. Apply the first plan, then start the second as a
  restructure of its own: clear `.restructure/`, re-hash the file, and write the anchors against the
  tree the first plan left. Run state describes one plan's edits, and a journal left in place would
  translate the new plan's coordinates a second time.

  Other Rust operations compose in one plan, **in the right order**. They once did not at all, for a
  reason that was nothing to do with anchors: the backend reported each operation as a single edit
  spanning from its first changed line to its last, so an extraction that rewrote two distant places
  swallowed every untouched line between them. It now reports one hunk per changed region, so the
  lines between stay addressable and a plan can carry as many seams as you can order correctly.

  **Several `extract_method`s in one function compose only bottom-up**: last range first, so every
  operation's anchor sits *above* every edit an earlier one made. Each extraction replaces its
  statements with a call and writes the new function below the one it came from, so taken bottom-up
  no anchor is ever translated through another extraction. Taken top-down, every later anchor has to
  be, and on the lifecycle destructure's plans (2026-09-23) those plans did not apply. The engine
  does not re-anchor them for you.

  **An `extract_method` range may not hold an early exit of the function around it.** rust-analyzer
  copies a `return` in the range verbatim into the new function, whose return type is not the
  caller's: plan 10 of the destructure applied six such extractions over `start_session_core` and left
  seven `E0308`s (and where the types happen to agree, the caller's exit is silently skipped). The
  backend refuses such a range as `this seam cannot be cut here:`, naming each line, before a server is
  asked — so a plain `check` reports it too. A `return` inside a closure, an `async` block or a nested
  `fn` within the range leaves that body, not the caller's, and is allowed. The check is lexical:
  strings and comments are masked first, and a `return` a macro expands to (`bail!`) is not seen —
  `apply`'s compile gate catches what that leaves.

  **Except a range that runs to the end of the function, ending with its tail expression.** There
  rust-analyzer keeps the `return` verbatim, writes the new function's return type from the tail's
  (which is the caller's), and the call replaces the range as the caller's tail
  (`fn level(x: bool) -> Result<u32, String> { base_or_early(x) }`), so a `return` means what it
  did. A `?` in the same tail propagates the same error type. The end must be the body of a named
  `fn`: the end of an `if` block, a `match` arm, a closure or an `async` block inside it is refused
  as before. A range ending with a **statement** — the body's last `return …;` — is refused too:
  rust-analyzer then rewrites every `return` into an `Option` it matches at the call, and the caller
  is left with no tail (`E0317`). Where the types could still differ (an `impl Trait` return the
  assist spells out) nothing lexical can tell, and the compile gate is what catches it.

  **Two more ranges are accepted**, and `check` accepts and refuses them exactly as `apply` does. A range
  that is the whole body of a match arm or `if`/`else` branch whose construct is itself in tail
  position (recursively up to the function body) keeps its `return`s verbatim, as above. A run of
  `return Err(<e>)` guards in the middle of a function returning `Result` — at any depth inside `if`,
  `match` and loops — is **lifted** into `fn name(..) -> Result<()>` called as `name(..)?;`;
  `return None` guards in an `Option` function lift to `Option<()>` the same way. Refused, naming the
  line or binding: a value `return` in the middle of the function, error guards mixed with a value
  return, guards in a function that returns no `Result`, guards beside a labelled `break`/`continue`,
  and a guard run that declares a binding the code after it reads (end the range before its `let`).

  **What `extract_method` writes** is cleaned up before the edit is produced, and only in the new
  function: the comments the assist dropped are put back beside their statements (or the operation is
  refused naming them); `&PathBuf`/`&String`/`&Vec<T>` parameters are written `&Path`/`&str`/`&[T]`
  unless the server's diagnostics say the body needs the owned type (a note says which); a unit body is
  not wrapped as `Ok(if …)`; `field: field` is `field`; a type the signature names that the file does
  not import is spelled the way the function the range came from spells it (refused when it spells it
  two ways or none); and where the caller returns a one-argument `Result` alias the new function does
  too. More than seven parameters, or a tuple return of three or more, is noted, never rewritten.
  No `use`, type alias or parameter struct is ever written.
- **`apply` is judged by the compiler.** After its operations, `apply` runs `cargo check
  --all-targets` over every package owning a file it changed (test targets included, because moves
  re-point imports tests use). A failure fails the run with the compiler's errors; the edits stay on
  disk and in the journal for inspection, and the message names the touched paths and the journal to
  remove when rolling back. A fresh apply first checks the packages owning the files the plan names,
  and refuses — writing nothing — when that baseline already fails, so a pre-broken tree is never
  blamed on the plan. A dry run, and a run continuing a journal, skip the baseline.
- **A degraded index is refused.** rust-analyzer finishes loading even when a build script failed,
  and then answers as though the generated code did not exist (`req: _`, imports it cannot find). It
  says so only through its `experimental/serverStatus` health; any health but `ok` — `warning`
  included — refuses the run as `rust-analyzer's answer was unusable:`, quoting the server's message.
  This holds against a warm `tddy-index-daemon` too.
- **An extracted signature holding an untyped `_` is refused.** rust-analyzer writes `_` for a type
  it has not inferred (`x: _`, `-> Vec<_>`, `-> (_, _)`), which is `E0121` in an item signature. The
  elided lifetime `'_` is not one: `state: RosterState<'_>`, a borrowed view passed as a parameter, is
  accepted.
- **Code rust-analyzer treats as inactive ends a wait instead of stalling it.** An item under a
  `#[cfg]` the server has switched off (`#[cfg(not(unix))]` on macOS) is listed in the outline but
  never resolves: a hover on its name is `null` however long the index has been ready, which is how
  lifecycle plan 02a's `check --deep` ran until it was killed. Once the index is loaded, a `null`
  hover is checked against the server's pull diagnostics, and an `inactive-code` diagnostic there
  ends the wait. A caller survey (`move_module_to_crate`, `move_cluster_to_crate`, the
  `extract_module` reach) still asks for the item's references, takes the server's empty answer and
  says so on the progress line. Every item's callers are surveyed only under the cfg the server
  evaluated, so a caller inside inactive code elsewhere is not re-pointed. An operation acting *at*
  such code, such as a rename, is refused as `this seam cannot be cut here:`, naming the line.
- **A file in no crate's module tree is refused instead of waited on.** rust-analyzer lists the
  symbols of a file no `mod` declares and resolves nothing in it, however long it is given. Once the
  index is loaded, a `null` hover is checked against the server's pull diagnostics, and an
  `unlinked-file` diagnostic there refuses the operation as `this seam cannot be cut here:`, naming
  the file and quoting the server. That is how a warm `check --deep` anchored in a module the
  previous `apply` created used to run for ever: the server had never been told of it.
- **A warm `tddy-index-daemon` tells its server what changed on disk between requests.** Before a
  warm server is handed to a request, the daemon compares the root's `*.rs`, `Cargo.toml` and
  `Cargo.lock` files (not under `target/`, `node_modules/` or any hidden directory) with what they
  were at the previous request, and sends `workspace/didChangeWatchedFiles` for each one created,
  changed or deleted. So a module an earlier `apply` wrote, or a file written by hand, is seen by the
  next `check --deep` without restarting the daemon. rust-analyzer's own watcher did not see them on
  this workspace. The walk costs about a fifth of a second per request here.
- **`extract_module` restores the imports its own assist loses, and refuses when it cannot.** The
  items move out of the scope of the file's `use` declarations, so the backend asks rust-analyzer for
  an import at each name left unresolved. Where the server offers several paths for one name, the
  file's existing imports decide — by an exact path match, then by a module the file already imports
  from, then by the **crate** the file binds that same name from. Where none of the three settles it,
  the operation refuses and names the candidates rather than guessing.
  The paths written inline in the moved code are re-rooted for the module being one level deeper:
  `super::x` gains one `super::` (`self::x` becomes `super::x`), except where the path stays inside
  a module the moved code itself declares; strings, comments and `use` items are untouched, and a
  `pub(super)` field of a moved struct is rebased like a `pub(super)` item. The count is reported as
  a `paths: N path(s) re-rooted for the new module` note.
  A path whose first segment is a module the *parent* declares (`visibility::WIDENED`, beside
  `mod visibility;`) gains `super::` too, since the new module is that module's sibling — unless the
  moved code might bind the name itself (any `use` mentioning it, a `mod`, a local or a parameter of
  that name), in which case none of that module's paths are touched; a `.name` member access or an
  `a::name` segment is not a binding.

  A second, lexical step then carries across every name the parent binds by `use` that the moved code
  uses and the module does not bind: the server cannot report a name unresolved when the prelude
  resolves it (`Result` rebound to the crate's one-generic alias would silently become the
  two-generic `std::result::Result`), so the parent's own import, rebased one level deeper, is copied.
  Surplus ones are removed by the tidy step.

  The crate tier exists because a re-export gives one item two paths. `tddy-core` publishes
  `pub use error::{BackendError, ParseError, WorkflowError};`, so a file writing the canonical
  `tddy_core::error::ParseError` is offered the shorter `tddy_core::ParseError` — the same type under
  a different string, which neither of the first two tiers can match. Before the crate tier, one
  extraction was refused three candidates deep over exactly that.

  **Two candidates rooted in the same crate is still a refusal**, and so is a name the file does not
  already bind. Qualifying the name fully inside the anchored range settles it either way, but reach
  for that only after reading the refusal: it writes a fully-qualified path into production code
  permanently.
- **`extract_module` refuses when another file references what would move — unless you ask for a
  facade.** The module is reached by a different path than the items are now and rust-analyzer
  rewrites no reference it did not move, so a caller elsewhere would only surface at compile time.
  The refusal names each item and the files referencing it.

  `reexport` is the cheap way past it, and it touches no caller: `"glob"` leaves one
  `pub use <name>::*;` in the parent, so `crate::core::context_manager::create_shading_pdf` goes on
  resolving through the re-export. `"named"` leaves one grouped `use` per visibility tier, covering
  only the items something outside the new module reaches. Absent, or `"none"`, is the refusal above.
  A parent `foo.rs` may own a `foo/` directory in Rust 2018, so the facade survives a later
  `extract_module_to_file` with no rename to `mod.rs`.

  **A `named` facade that names nothing is reported, not refused.** A seam whose items are all reached
  only from inside it legitimately needs no facade, so the operation succeeds and says so on stdout as
  a `note:` line — a facade asked for and absent is otherwise visible only in the diff.

  **A `named` facade refuses an item whose own module it would not carry.** A nested item is reached
  *through* the module holding it, so re-exporting that module keeps `parent::nested::buried`
  resolving and naming the item as well would publish `parent::buried`, a path no caller used. Where
  something outside reaches the nested item but nothing reaches its module, no line would keep the old
  path resolving and the operation refuses — `reexport: glob` covers that case, because a glob
  re-exports the module too.

  The refusal only ever concerned items reached by a **module path** — free functions, structs, enums,
  statics, consts, type aliases. An inherent associated function or method is reached through its
  *type*, so the `impl` carrying it can move to any module in the crate with no caller anywhere
  changing. **Moving a whole `impl` is free of caller churn**, and is the cheapest restructuring move
  Rust has.

  **Free of callers is not free of seams, and the difference decides whether a plan runs.** Four
  geometries look alike and only one blocks — measured, not assumed:

  | Geometry | Outcome |
  |---|---|
  | A whole `impl` moves; the parent calls its methods | **Succeeds.** A method is reached through its type, so there is nothing to rewrite |
  | A path-reached item moves; the parent still names it | **Succeeds.** The assist rewrites the reference and the import pass restores the binding — which is why an in-file reference "costs nothing" |
  | Some members of an **inherent** `impl` move while a sibling left behind calls them | **Succeeds.** The assist writes `mod … { use super::Gauge; impl Gauge { … } }`, so they stay methods of the same type. It also inserts `modname::` before the moved member's name in every call to it, none of which is Rust: `self.modname::doubled()` and `Self::modname::doubled(…)` from a member left behind, `Gauge::modname::doubled(2)` (or through a type alias) from the file's `mod tests`. The backend undoes exactly those rewrites — the placeholder after a `.` or after a type qualifier, never after `super`/`self`/`crate`, which reach a moved *free* item and are the rename's. A private member comes out `pub(crate)` (below) |
  | **Some members of a trait `impl` move while a sibling left behind calls them** | **Refused.** The new module would hold a second `impl Meter for Gauge` (`E0119`) and each half would lack the other's items (`E0046`) |

  Only the last is a blocker, and no ordering fixes it: an `impl` body cannot hold a `mod`, so the
  sibling can be moved neither out of the way first nor after. Grow the seam to carry the whole `impl`,
  or cut it where nothing crosses. The refusal fires before the assist runs and names the member, the
  `impl` it belongs to, and the lines its siblings reach it from.

- **`extract_module` reports every visibility it had to widen, and preserves the rest — except inside
  an `impl`, where it reports but does not restore.** The assist rewrites what it relocates to
  `pub(crate)`. For a **path-reached** item, what nothing outside the new module reaches is put back as
  it was written, so a seam that carries a private helper along with its only caller keeps the helper
  private. Prefer such seams: cutting between a helper and its only caller is what forces a widening.
  A type that no path reaches stays widened too when the signature of a widened item names it (a
  return or parameter type, a `where` clause, a field, an alias or `const` type), repeated until nothing
  new is kept; callers reach it by inference, and narrowing it would leave a `pub(crate)` signature over
  a private type.

  A **relative** visibility is rebased for the module one level deeper so it keeps meaning "visible in the same place": `pub(super)` becomes `pub(in super::super)`, `pub(in super::x)` gains a `super::`, `pub(self)` becomes `pub(super)` and `pub(in self::x)` becomes `pub(in super::x)`; `pub`, `pub(crate)` and `pub(in crate::…)` are unchanged.

  A relocated **`impl` member** is different, and deliberately so. It is reached through its type, so
  no module path names it and the survey that decides restoration rightly does not descend into an
  `impl` — which means the member stays `pub(crate)`. That widening is now *named* on stdout and
  recorded on the journal entry, but it is not undone: narrowing it back would be `E0624` for a private
  method with a sibling-module caller, which is safe today precisely because the item stays widened.
  So **expect a private method to come out `pub(crate)` and stay there**, and account for it as a real
  consequence of the seam rather than looking for a way to prevent it.
- **`extract_module` refuses a module name the parent has already taken.** The name is the one piece
  of text an extraction invents, and the only name a facade can collide on — every other name in the
  module was already unique, and an extraction only moves names *out*. A `mod report {` written beside
  an existing `pub mod report;` is `E0428` and the assist writes it without complaint, so the run would
  report success against a crate that no longer compiles. The check is lexical: it reads `mod`
  declarations and `use` bindings outside the seam, and a declaration *inside* the seam does not count
  because it moves into the new module and vacates the name. A module already extracted to its own file
  is out of reach of a lexical read; only same-file bindings are seen.
- **An extraction refuses a seam that would separate an attribute's string path from the item it
  names.** `#[serde(default = "default_extend")]` reaches an item the way a call does, but
  `textDocument/references` on the helper does not report that site — serde builds the call from the
  string's *contents*, so the identifier it generates has no span in the source. The stranded check is
  therefore blind to it, the visibility pass narrows the helper back to private, and the failure lands
  inside generated code. Only an unqualified name is weighed: a qualified one resolves the same from
  either side of the seam. `doc` attributes are excluded — their strings are prose.
- **`extract_module_to_file` names the new file itself**, after the module. There is no `to` field.
- **`extract_module`'s selection must cover whole items including their doc comments.** A doc
  comment belongs to the item below it, so a selection starting at `pub fn` leaves that item out.
- **`inline_method` rewrites callers in every file, and removes the definition only once it has
  rewritten them all.** A call sitting inside a macro invocation — `format!("{}", scaled(x))` — is
  one rust-analyzer will not rewrite, and the inline then leaves both that caller and the definition
  in place.
- **`remove_unused_param` drops one parameter from the declaration and from every call site, in
  every file.** `name` is the parameter. rust-analyzer offers the removal only for a parameter the
  body never reads, so naming a used one is refused — the refusal names the parameter and says it is
  used, and no file is written. A `name` that is not a parameter of the function is refused too.
- **`convert_tuple_return_to_struct` turns `-> (A, B)` into `-> Name`**, a new tuple struct that keeps
  the function's visibility, and rewrites every destructuring caller (`let (a, b) = f()` becomes
  `let Name(a, b) = f()`). rust-analyzer names the struct after the function; the engine has the
  server rename it to `name`, declaration and callers together. A function with no return type is
  refused. Both operations need `name`; a plan without it is malformed.
- **`extract_method` with `variant: "module"` is refused on a range that reads `this`.** TypeScript
  omits the module scope for such a range rather than reporting it inapplicable, so the operation
  refuses instead of quietly extracting a method.
- **Extraction placeholders are renamed by the engine**, not by string replacement — and the rename
  is *verified* rather than assumed. It has a blind spot: rust-analyzer rewrites references to the
  items it moved as `modname::Item`, and a reference already sitting inside another extracted module
  cannot be renamed, because from that scope `modname::Item` never resolved and rust-analyzer does not
  rename an unresolved path. That once produced nine such sites and fifteen compile errors from an
  operation that reported success. The operation now refuses when the placeholder occurs more often
  than it did before the assist ran, naming the lines.

  **`extract_variable` has no fixed placeholder, and neither does `extract_method`.** rust-analyzer
  names the `extract_variable` binding from the expression (a read of `self.clones` becomes
  `let clones`), and names the function of an `extract_method` range that initialises a `let` after
  the binding (`fn managed`), so the engine finds the one `let` (resp. `fn`) the assist added and
  renames that to the plan's `name`. A `name` equal to rust-analyzer's own choice is kept without a
  rename. The operation is refused as `rust-analyzer's answer was unusable:` only when the assist
  introduced no such declaration, or more than one. Two limits are rust-analyzer's: each
  operation replaces **one** occurrence of the expression (a field read three times needs three
  operations), and the assist decides between `&self.x` and `self.x` from the autoref it sees.

  The refusal names **which of two causes** it hit, because they want opposite advice. A leftover
  inside an already-extracted *module* is an ordering mistake, and the rule that avoids it entirely is:
  **extract a definition before anything that references it.** Line order and dependency order are
  different axes and dependency order wins — build a small DAG of which seams define symbols other
  seams use, topologically sort it definitions-first, and use line order only to break ties.

  A module the file **already had** — its `mod tests` — reads the same lexically and is not an
  ordering mistake either. The one such leftover known is repaired before the check runs: in
  `mod tests { use super::base; … base() }` the assist repoints the import to
  `use super::modname::base;` *and* rewrites the call to `modname::base()`, which names nothing from
  inside `tests`. The backend puts the call back where the placeholder starts its path, the reference
  sits in a module other than the placeholder's, and that module's own `use` binds the moved name.
  With `use super::*;` the rewritten call resolves through the glob and the rename finishes it, so it
  is left alone. Any other leftover in such a module is refused with wording that names this case:
  reach the item through `use super::*;`, or cut the seam where that module does not name it.

  A leftover inside an **`impl`** is not an ordering mistake and reordering cannot fix it. One real
  split was reordered in full and produced byte-identical refusals at identical offsets, because the
  reference was merely *in the file* rather than inside an already-extracted module. Grow the seam
  instead. The check that predicts this before any index is paid is `restructure check`.

### `extract_class` is hand-written

Neither engine has an extract-class or a move-member refactor, so this one operation is performed by
the sidecar itself. The plan still carries only intent and the parser still rejects code-bearing
fields; what is relaxed is that the result is authored by this package rather than by TypeScript.

- The anchor must cover **whole class members**. A partially covered member is refused.
- The state the moved members read is bound through a constructor parameter, and the original class
  is left holding an instance and delegating to it.
- Members whose meaning would change on the way out are **refused by name**: a `super` call, a
  `#private` read, a write through `this`, a call to a member staying behind, an accessor, a static,
  a decorated member, an overload, a destructured parameter.
- Prefer the engine-backed route where it applies: for `this`-free members, `extract_method` with
  `variant: "module"` followed by `move_symbol` yields a module of free functions instead of a class
  of statics, and every character of it comes from TypeScript.
- Indentation of relocated bodies lands wrong; `yarn lint:fix` corrects it. There is no Rust
  equivalent of that step — a crate without a `rustfmt.toml` is usually not rustfmt-formatted, and
  running rustfmt would restyle code beyond the move and destroy the diff's reviewability. Rust
  extractions have not been observed to need it.

## What a plan may not contain

`create_file`, `insert_text`, `delete_range`, or any `text` / `code` / `content` field. The parser
rejects all of them, `extract_class` included. (`type` and `expr` are the two fields that carry Rust
syntax, and each is one parsed type or expression, never a statement or an item.) This is the guarantee that no hand-written code
enters a restructure *through a plan* — distinct from, and stronger than, the claim that every
character of a result comes from an engine, which `extract_class` alone does not meet.
