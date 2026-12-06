# 2026-12-06 — InstrumentedRpcService records the serving listener

**Type:** Feature

`InstrumentedRpcService::new(inner, metrics, listener)` takes the serving path the wrapped service
answers on, and every call it records carries it as the `listener` label on `tddy_rpc_requests_total`
and the duration histogram — so the web, Desktop, LiveKit-roster and agent-socket surfaces are told
apart in one family. The recording itself is unchanged: one timed `rpc_completed` per call.
