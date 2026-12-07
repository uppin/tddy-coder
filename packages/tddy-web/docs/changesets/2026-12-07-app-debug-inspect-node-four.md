# 2026-12-07 — n4 `inspect`: the connection-provider registry exposes its non-secret slice

**Type:** Feature

`src/app/rpc/connections/registry.tsx`: both production creation sites of
`ConnectionProviderRegistry` (the app root's `ConnectionProviders` and the per-component fallback
in `useConnectionProviders`) create it through one helper that registers the registry's non-secret
slice as a debug state reader named `connections.providers` (`registerDebugStateReader` from
`tddy-react-commons/debug`) — the registered wires, in precedence order, and how often that changed
(`ConnectionProviderRegistry.debugState()` in `tddy-client-web`). The providers themselves —
transports and clients — are deliberately left out (`#app-debug` n4).

Registering replaces any previous reader of the name, the reader registry's documented semantics,
so the reader points at whichever registry registered last; in the app that is the root
`ConnectionProviders` registry, the one in scope.

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
