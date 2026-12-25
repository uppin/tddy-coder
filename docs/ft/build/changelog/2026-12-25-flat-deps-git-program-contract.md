# 2026-12-25 — Seven crates take the git program from their caller

The contract part `tddy-git-exec-contract` holds `GitProgram`, the git executable somebody has already resolved. `tddy-git`,
`tddy-session-worktree`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-zed-extensions`, `tddy-agent-backend` and
`tddy-presenter` take it from their caller instead of depending on `tddy-git-exec`, so seven flat-dependency allowlist rows
are gone (`P415`, `P471`, `P495`, `P545`, `P551`, `P579`, `T64`: 592 → 586 `P` rows, 69 → 68 `T` rows).

`TDDY_GIT_BIN` keeps its meaning: unset is `git` on `PATH`, set must name an executable file. A value that does not is
refused where the program is resolved (binary start-up, context-directory preparation) rather than at the first git command,
and the daemon's Telegram wiring then disables inbound session control with a warning.
