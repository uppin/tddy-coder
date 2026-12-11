# 2026-12-11 — A daemon shutdown ends every agent through a termination task and waits

A daemon shutdown stops each of its agents the way a Terminate does. It starts one
termination task per agent that dies with the daemon — non-tmux mains, process tabs,
sandbox runners — waits for all of them, and only then stops the rest (terminals,
jails). An agent that honours SIGTERM finishes its own shutdown; a frozen one is
captured and killed after its grace. tmux-run agents keep running, and the next start
re-attaches them.

Desktop quits wait up to the stop grace plus the capture budget plus 10 s. The
supervisor's production grace (55 s) and the unit stop timeouts (70 s) cover that
wait.
