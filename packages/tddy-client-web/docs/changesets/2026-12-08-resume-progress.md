# 2026-12-08 — A resume streams its progress to the Resume toast

**Type:** Feature · `#live-truth` 2/5, PR [#1181](https://github.com/uppin/tddy-coder/pull/1181)

The regenerated `session_pb.ts` carries the two streaming RPCs, their request and event messages,
`ResumeMode` and the two new `StartPhase.Step` values, for the web's streamed resume and the
fixtures' in-memory backend.
