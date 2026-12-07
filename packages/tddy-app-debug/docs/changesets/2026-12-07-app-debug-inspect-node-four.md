# 2026-12-07 — n4 `inspect`: the eval answer-kind classifier learns the three inspect answers

**Type:** Feature

`src/eval.rs`'s `the_answer_kind` — the mismatch classifier that names what a window answered
with — gained the three arms the proto's new inspect answers needed
(`#app-debug` n4): `StateReaders` is "a state-reader list", `StateValue` is "a state value",
`DomMatches` is "DOM matches". No eval behaviour changed; the match went non-exhaustive the moment
the variants existed.

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
