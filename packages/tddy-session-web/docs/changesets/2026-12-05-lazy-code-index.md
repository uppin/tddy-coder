# 2026-12-05 — The header reads "Index not loaded"

**Type:** Fix

`codeIndexStatusOf(IDLE)` is `{ kind: "notLoaded" }`; an ended watch stays `{ kind: "idle" }`.
`SessionIndexingIndicator` shows *Index not loaded* (`data-state="not-loaded"`) for `notLoaded` and nothing
for `idle`. `CodeIndexStatusStrip` reads `notLoaded` as *Code index starting…* and marks it `idle`.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
