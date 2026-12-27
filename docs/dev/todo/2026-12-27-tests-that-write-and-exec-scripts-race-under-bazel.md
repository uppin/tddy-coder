# 2026-12-27 — Tests that write a script and exec it can fail with "Text file busy" under Bazel

**Category:** Known failing test (a race, seen only under Bazel)
**Source:** `#1402`'s Bazel run: `//packages/tddy-host-roster:test-host_launch_tools_shim_acceptance`

`std::fs::write` holds a write descriptor to the script while it writes. When another test of the same
process forks in that moment, its child inherits the descriptor, and Linux refuses to exec the script
(`ETXTBSY`) for as long as that child holds it. `cargo nextest` runs each test in a process of its own, so
the required cargo checks do not show it. Bazel runs a test file's tests as threads of one process, and
nothing retries a failed test.

`tddy_sandbox_fixtures::executable_script::write_executable_script` is the fix: a short-lived child
writes the file, so the test process never holds the descriptor. #1417, #1419 and the change that added this
entry moved the places that had already failed.

**What is left:** about 136 places in 119 files that write a file and mark it executable themselves:
`tddy-session-lifecycle` 28, `tddy-daemon-rpc` 19, `tddy-agent-launch` 15, `tddy-e2e` 7, `tddy-spawn` 7, `tddy-coder` 6, `tddy-tools-cli` 6, `tddy-cli-sessions` 5, and 43 in 28 other crates. A few of them
only create a file that is never run. To list them again:

```bash
grep -rnE '(from_mode|set_mode)\(0o[57][0-7]{2}\)' packages --include='*.rs'
```

**Why it was not done here:** the change that added this entry repairs one failing test; this is a mechanical
change across 36 crates, most of which first need the test-only dependency.

**When:** before Bazel's tests become a required check, because from then on this race can block any pull
request. That change should also add a test that refuses a new place, with the directories and
never-run files it allows listed by name.
