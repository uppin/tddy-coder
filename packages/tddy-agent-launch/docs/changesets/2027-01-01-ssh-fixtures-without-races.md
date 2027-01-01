# 2027-01-01 — The ssh tests' server keeps its port, and a failed clone says why

**Type:** Fix

`real_git_interop` failed once on CI with `assertion failed: start.is_checked_out_at(…)`, which names neither git's error
nor the server's. The fixtures it shares with the other ssh suites had two races.

- **The server's port is its own from the start.** The fixture looked for a free port, let go of it, and had `sshd` bind it.
  When another program took the port in between, `sshd` ended, its error went to `/dev/null`, the readiness check was
  answered by the other program, and only the clone failed. Now the fixture binds one listener, keeps it, and starts an
  `sshd -i` for each connection. Nothing waits for the server to come up.
- **The agent is ready when it answers.** `ssh-agent` makes its socket file before it listens on it. The fixture waited for
  the file; it now waits until `ssh-add -l` gets an answer.
- **A failed clone shows its cause.** `assert_checked_out_at` panics with git's exit status and last lines, and with the
  server's log.

A taken port gives the same failure as the one on CI, as fast. Whether it was the cause that time is not known: hundreds of
repeats of the test did not bring it back.
