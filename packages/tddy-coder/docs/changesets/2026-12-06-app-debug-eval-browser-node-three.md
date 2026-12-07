# 2026-12-06 — n3 `eval-browser`: the served dashboard forbids framing

**Type:** Feature

`web_server.rs` answers every response with `Content-Security-Policy: frame-ancestors 'none'` and
`X-Frame-Options: DENY` (`#app-debug` n3, threat T8) — the bundle, the SPA routes, `/api/config`
and `/rpc` alike. An app debug eval prompt shown inside a frame is auto-denied by the page, so a
clickjacking page can never run a script with the operator's sign-in; the headers close the framing
path for the whole dashboard, not only the prompt.
