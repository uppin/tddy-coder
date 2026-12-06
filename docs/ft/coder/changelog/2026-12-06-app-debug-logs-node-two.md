# 2026-12-06 — App debug tools: a granted session tails a dashboard window's DEBUG logs and sets its log mask

Node n2 (`logs`) of the `#app-debug` streak: over the new daemon→page request path — a `Request`
frame on the window's attach stream, answered by `AnswerRequest`, bounded (10 s deadline, 16
pending per window, 10 requests per session per second, single-use answers accepted only from the
window the request went to, every outcome audited) — a granted session's agent can:

- **`AppDebugReadLogs`** — tail the window's captured log lines from a cursor: every `debug`
  namespace and `console.*` call the page makes while attached, held in a 2,000-line ring buffer
  with a monotonic cursor and cleared on detach, with daemon session tokens (`v2.…`) and
  `Bearer …` values redacted before a line is stored.
- **`AppDebugGetLogLevel`** — the window's current `debug` mask and the namespaces it has seen.
- **`AppDebugSetLogLevel`** — set or reset the mask (`tddy:*` namespaces only, refused
  `invalid_argument` at the daemon before the window is reached). Window-scoped and **not
  persisted**: a reload restores the configured mask.

The dashboard page captures its own logs and answers the requests; a request it does not own is
left for the node that owns it. Everything stays gated by n1's gate, written to the audit trail,
and fail-closed.
