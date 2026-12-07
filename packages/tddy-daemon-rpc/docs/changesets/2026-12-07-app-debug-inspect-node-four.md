# 2026-12-07 — n4 `inspect`: the two inspect tools served on the exec-tool handler

**Type:** Feature

`exec_tool/app_debug_inspect.rs` (new, beside `app_debug_eval.rs`): the `WindowRequest` bodies
`AppDebugReadState` (`ReadState { name }` — an empty name lists the readers) and `AppDebugQueryDom`
(`QueryDom { selector, root, limit, styles }`) ask for, with the argument types the tool schemas
declare enforced rather than coerced; and the mapping of the three inspect answers
(`StateReaders`, `StateValue`, `DomMatches`) to the tool's JSON result, `box` `null` when the
window gave none.

`exec_tool/app_debug.rs`: the two tools carry their `window_id` into the gate's call (condition 6),
their requests travel `tddy-app-debug`'s request pump like the log tools', and a completed answer
is audited `completed` under the admission's own audit id. The wrong-answer refusal is now
kind-relative — a log answer to an inspect tool, an inspect answer to a log tool, and an eval
answer to either are refused and audited, never misread; the pump's own refusals still pass through
bare (`#app-debug` n4).

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
