# 2026-12-06 — The toast says why the claim failed, and the resume retries

**Type:** Bug Fix

`TerminalControlOverlay` shows the holder only when one exists (`holderScreenId` non-empty).
With nobody holding the lease it says the claim's state instead
(`data-testid="terminal-control-claim-notice"`): why the last automatic claim failed — an RPC
failure or the claim's timeout, from `controlState.failure` — while the claim keeps retrying
underneath, or that a claim is in flight. "Controlled by another screen" against an empty id
is no longer a rendering the toast can produce.

The session **Resume** button (`ResumeButton` — the main pane toolbar's and the inspector
Details tab's) spins and is disabled while a resume attempt runs. A failed resume starts
`useResumeRetryCycle`: the attempt re-fires on the terminal claim's back-off
(`tddy-terminal-web`'s `retryBackoffMs`, capped doubling with jitter) until it lands, the
selection moves to another session — the cycle does not follow — or the operator cancels it.
While the cycle runs the drawer shows `ResumeRetryNotice` (current error, "retrying in Ns"
countdown, Cancel) in the pane-error's place, so the failure is said in one place.
`useSessionsDrawerPaneActions`'s `handleResume` starts the cycle; the stopped Agent tab's
toast keeps its direct, no-cycle `resume()`.

Feature: [docs/ft/web/session-drawer.md](../../../docs/ft/web/session-drawer.md) § Terminal
Control, § Resume — spinner and retry cycle.
