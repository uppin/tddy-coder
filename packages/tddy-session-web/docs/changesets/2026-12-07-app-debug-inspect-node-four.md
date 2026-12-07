# 2026-12-07 — n4 `inspect`: the session runtime and notification registries expose their non-secret slices

**Type:** Feature

Two stores opt in to the app debug tools' state readers (`#app-debug` n4):

- `src/sessionRuntimeRegistry.ts`: `SessionRuntimeRegistry.debugState()` — which sessions are
  mounted, which is focused, and each one's byte counters and last-received moment. The connections,
  hints and input callbacks are deliberately left out: routing internals and live handles are not a
  non-secret slice. Registered as `sessions.runtime` where the drawer's runtime registry is created
  (`src/useSessionsDrawerRuntimeRegistry.ts`), so the reader follows the live instance.
- `src/lib/sessionNotificationRegistry.ts`: `SessionNotificationRegistry.debugState()` — each
  session's activity, attention and seen moments. The app-lifetime singleton registers it as
  `notifications.registry` at its own definition.

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
