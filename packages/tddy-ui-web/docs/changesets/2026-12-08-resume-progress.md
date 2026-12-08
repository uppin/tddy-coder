# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

`Toast` renders a `progress` node under its message — what its action is doing while it runs — before
its error slot. The node is the caller's to build; the toast only places it.
