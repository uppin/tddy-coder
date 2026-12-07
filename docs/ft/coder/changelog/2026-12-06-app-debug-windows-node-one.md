# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

The `AppDebug*` session tools land for tddy-coder repo projects: the operator's running dashboard —
a browser tab or the Tddy Desktop webview — attaches to its daemon, and sessions the operator
switched on reach it. Node n1 (`windows`) of the `#app-debug` streak ships the gate: eligibility by
a Settings URL list (seeded with the canonical remotes, rendered and settable only when a matching
project exists), per-session grants held in daemon memory only, window attach with the target
attested by the transport and an in-window banner, `AppDebugListWindows`, and a daemon-owned
write-ahead audit trail whose latest entries the Settings section shows. Every setter refuses an
agent's token, every failure refuses, and every call is audited. Later nodes add the request path,
capture and log tools, browser eval with per-call approval, state readers and DOM query, and the
desktop's native evaluator.

Feature doc: [app-debug-tools.md](../app-debug-tools.md).
