# 2027-01-02 — The peer registry has no roster subscription; tests poll its 500 ms tick

**Category:** Deferred from `#queue-truth` 10/12
**Source:** `fails_only_the_agents_of_a_daemon_that_goes_away` race fix (PR #1706)

`CommonRoomPeerRegistry` (`tddy-daemon-livekit`) replaces its remote entries from the room's participants on a
500 ms tick and offers only reads (`snapshot_remotes`, `list_eligible_daemons`). Nothing announces that a peer
arrived or left, so a test that must act after a daemon has gone from a daemon's roster can only read the roster
until it says so — `Fleet::await_roster_of_a` in `session_agent_remote_acceptance.rs` lists the eligible daemons
every 400 ms for up to 45 s. The #1706 fix made that wait exact (A's roster names B and not C) and added no new
poll, but it is still a poll.

**Why deferred:** an event barrier needs a product hook — a subscription on the registry's snapshot
transitions, which `apply_snapshot` already computes — and that is a change to `tddy-daemon-livekit` and to the
`EligibleDaemonSource` port, out of the scope of a work-queue node.

**What would close it:** a broadcast of the registry's arrivals and departures (fed from `apply_snapshot`) and a
test helper that awaits the departure of a named peer on it, replacing the 400 ms loops of this suite and of the
multi-host suites that wait on discovery.
