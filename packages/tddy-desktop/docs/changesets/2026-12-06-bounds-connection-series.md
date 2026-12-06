# 2026-12-06 — The desktop's in-process RPC is counted

**Type:** Feature

The in-process `MultiRpcService` the desktop's webview reaches is wrapped with
`InstrumentedRpcService` under the `desktop` listener when the embedded daemon built a registry —
previously the one serving path no metrics reached (`tddy_rpc_requests_total` was web-only). A
daemon with no `metrics:` section and no store serves exactly as before.
