# 2026-11-30 — The monitor answers a wait's end with a stopped line

**Type:** Feature

`tddy-tools monitor` reads the stream answer's `stopped`: cause `timed_out` (the window passing
with nothing to hand) is the stream's heartbeat, re-armed silently; any other cause — the
operator's cancel, an agent stop, a newer wait taking the watches over — is printed as a
`stopped` line and the monitor exits 0, rather than looping on or dying on the old refusal
wording. The old `Superseded` / "holds none of these watches" refusals no longer arrive.
