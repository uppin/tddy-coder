# 2026-12-07 — n4 `inspect`: the state and DOM bodies on the window request path

**Type:** Feature

`proto/app_debug.proto` gains the inspect half of the daemon→page request path (`#app-debug` n4):

- `WindowRequest.read_state = 7` — `ReadState { name }`; an empty name lists the registered state
  readers, a name reads one.
- `WindowRequest.query_dom = 8` — `QueryDom { selector, root, limit, styles }`: a read-only CSS
  selector query, optionally inside the first element `root` matches, with the per-element limit
  (page default when 0, at most 50) and the computed-style properties to report (at most 20).
- `AnswerRequest` gains `StateReaders { names }`, `StateValue { name, json, truncated }` and
  `DomMatches { total, elements }` with `DomElement { tag, id, classes, attributes, text, box,
  visible, styles }`.

The generated TypeScript surface (`gen/app_debug_pb.ts`) was regenerated from it; the same
regeneration is mirrored in `tddy-rust-typescript-tests/gen`, which has no changeset directory of
its own.
