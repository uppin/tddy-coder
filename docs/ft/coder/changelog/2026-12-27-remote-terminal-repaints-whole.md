# 2026-12-27 — A remote terminal is redrawn whole after a resize or a resync

When `tddy-coder` ran without a terminal of its own, as it does under a daemon, a remote client that asked for a
snapshot got a blank screen, and one that resized its terminal lost all the text that had not moved. Both now get the
whole screen.
