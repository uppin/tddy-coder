# 2026-12-31 — A Warp session in tmux no longer loses its resume token

When `warp` ran in tmux and exited right after printing its `warp --resume <TOKEN>` line, tmux could
drop that line, and the next Resume started a fresh conversation. The pane now stays until tmux has
read everything `warp` printed, so the line is on the final screen the daemon reads. Stopping
and deleting the session still act on `warp` itself.
