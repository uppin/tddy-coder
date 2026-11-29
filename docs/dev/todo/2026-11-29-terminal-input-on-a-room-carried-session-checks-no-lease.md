# Terminal input on a room-carried session checks no lease

**Status:** open · **Found:** 2026-11-29 (while fixing the split-registry claim refusal)

A session's control lease lives on the daemon that owns the session
(`CliSessionManager::claim_control`), and the web claims it there
(`useTerminalControl` — both the auto-claim and the "Claim terminal" click, since the
split-registry fix). But on a session carried over its own LiveKit room the **input** is served by
the session's own process, whose terminal coordinate enforces nothing:
`CoderTerminalControl::verify` answers `true` for every token
(`packages/tddy-coder/src/session_participant/terminal_session_service.rs`), and the daemon's
room-exposed PTY bridge (`pty_terminal_service`) checks no lease at all. So on those routes the
lease arbitrates nothing: a screen the daemon's watch reports as displaced can still type, and two
screens can interleave keystrokes.

Option: the session's own process verifies input chunks against the owning daemon's lease — it
already holds a channel to that daemon (it was spawned by it) — or the daemon's room bridge serves
the lease-checking bridge handlers instead of the bare PTY service. Both need a design pass: the
coder has no session token to present to the daemon's `verify` today, and the bridge would need the
lease port wired beside the PTY handle.

The watch side is already honest: `WatchTerminalControl` is refused by the coder's coordinate
precisely because its lease would lie, and the web watches the daemon's.
