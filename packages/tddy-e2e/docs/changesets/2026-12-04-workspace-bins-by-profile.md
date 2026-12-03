# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

`tddy_demo_binary` in `pty_clarification` returns `tddy_workspace_bins::workspace_bin("tddy-demo")`
instead of joining `target/debug` off the manifest dir, so the PTY suite finds the demo binary in
the profile it was built with. Cross-package entry:
`docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
