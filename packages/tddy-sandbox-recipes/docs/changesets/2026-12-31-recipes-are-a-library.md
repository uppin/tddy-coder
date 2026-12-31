# 2026-12-31 — The recipes are a library

**Type:** Refactor (#1663, `#flat-t4` n47c)

`RunnerPlanRequest::route` is a `JailRoute` (plain environment, `SecretSpec`s, `JailRouteFile`s). `HostBinaryLibraries`
left the crate; `lower_tools` still takes a `&dyn BinaryLibraries`. The crate depends on `tddy-sandbox-contract` and
`tddy-sandbox-rules`, not on `tddy-sandbox:api` or `tddy-agent-backend:api`.
