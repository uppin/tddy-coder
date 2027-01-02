# 2027-01-02 — `SessionToolClient` and `ConversationWorktrees` ports

**Type:** Refactor

- `api/` declares both; `SessionToolFacilitatingDaemon` implements them by calling this crate's free functions.
- The suites of the LiveKit, room-cache and streaming dispatch moved here from `tddy-tools`.
