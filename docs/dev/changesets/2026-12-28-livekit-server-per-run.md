# 2026-12-28 — Each LiveKit test run has a server of its own

**Type:** Bug Fix (test infrastructure)

`scripts/bazel-livekit.sh` named its server container `tddy-livekit-ci` on ports 7880 to 7882 in every worktree. Two
runs on one host therefore met in one container: the second could not start, and its cleanup then removed the server
of the first, whose suites failed with "did not become ready" and "error sending request".

- `scripts/livekit-ci-server.sh start` draws a random block of three ports for each run and draws again when Docker
  reports it taken. The draw is the one `./web-dev` uses (`draw_livekit_port_block` in `scripts/dev-livekit.sh`).
- It records the id of the container it created in the run's environment file, before the container starts. `stop`
  removes that id and nothing else; a run that recorded none removes nothing.
- `scripts/livekit-server-per-run.test.ts` runs two of them at the same time against a stand-in Docker that refuses a
  used name and a held port, as Docker does. CI runs it with the other script tests.
