# 2026-12-06 — A Coder host's scheduled shutdown can be set, extended and cancelled

- A **Coder workspace** host now serves the three **scheduled shutdown** operations it
  advertises:
  - **set** `at` — when auto-stop is off, it is turned on first (Coder refuses to extend a
    manual-shutdown workspace), then the deadline is set; a time in the past is refused
    before anything is sent.
  - **extend** `by` — the running build's deadline moves up to 24 hours later; a workspace
    with no deadline to extend is refused.
  - **cancel** — auto-stop goes off.
  Every operation refuses while the workspace is not running, reports a Coder refusal (for
  example a deadline beyond the template's maximum) in Coder's own words, and answers the
  state as Coder reports it *after* the change — not what was asked for.
- `HostService` serves `SetHostShutdown`, `ExtendHostShutdown` and `CancelHostShutdown`,
  routed to the host's parent daemon and answering the host's state after the change. SSH
  and daemon hosts keep refusing the schedule operations, naming their kind.

(#1126, `#host-roster` 7/10)
