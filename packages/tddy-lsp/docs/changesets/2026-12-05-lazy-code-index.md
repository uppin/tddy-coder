# 2026-12-05 — LspRegistry::touch and idle_timeout

**Type:** Feature

`LspRegistry::touch(&LspKey)` refreshes a held server's idle timer without spawning one, for a host that
knows a server is busy on work that sends it nothing. `idle_timeout()` reads the limit.

Cross-package record: `docs/dev/changesets/2026-12-05-lazy-code-index.md`.
