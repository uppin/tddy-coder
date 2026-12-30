# 2026-12-30 — The crate names the kernel's api, not the kernel

**Type:** Refactor

- `ActivityPorts` takes `AgentActivity`, `ConversationFrameFeed` and a new `user_dirs: UserDirs`;
  `PresenterObserverDeps` takes `user_dirs`.
- The re-exports of the notification types and of the kernel's user-path resolvers are gone.
- The suites that run over the real hub are in `whole/wiring-tests`.

`#flat-t4` 28 (#1593).
