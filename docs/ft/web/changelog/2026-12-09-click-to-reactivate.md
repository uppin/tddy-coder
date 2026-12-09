# 2026-12-09 — Clicking a was-live or disconnected session reactivates it

Selecting a session in the drawer that is not running but should be brings it back without a second
click. A was-live session's pane opens at once and one resume streams, its steps listed in the
Resume toast; a disconnected session streams a re-attach only — the agent is never relaunched — and
the toast reads "Reconnecting…", naming the daemon's reason with **Retry** when it fails. A stopped
session keeps today's behaviour: nothing starts, and the toast offers Resume. Selecting another
session cancels the reactivation in flight.

The project's pinned **main** entry now opens main's pane at once and then streams the ensure, with
the ensure's steps in the same toast; a refusal shows there with **Retry**, and a main the daemon no
longer has still opens the setup pane. (web)
