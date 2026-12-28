# 2026-12-27 — `tddy-coder` starts with LiveKit flags in a terminal

`tddy-coder --livekit-url … --livekit-room …` crashed at start when a person ran it in a terminal, or with `--stdio`. It
starts now and joins the room. Sessions started by the daemon were not affected.
