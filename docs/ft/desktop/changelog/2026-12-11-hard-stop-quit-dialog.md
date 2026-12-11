# 2026-12-11 — Quitting Tddy Desktop shows the agents it is stopping

Quitting Tddy Desktop while agents are running shows a shutdown dialog until every agent has
stopped: a progress bar with "N of M agents stopped" and an expandable list of the sessions still
being stopped, each with its current step. The shutdown runs off the UI thread and the app exits
by itself once nothing is left; a quit with no agent running is immediate and shows nothing. Force
quit — the dialog's button, or a second Cmd+Q — kills every remaining agent at once and exits.
