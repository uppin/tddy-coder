# 2027-01-02 — Agent launch names the host service's interface

**Type:** Refactor (#1720, `#flat-t4` 24c, second of four PRs for the node)

- `tddy-agent-launch` names `tddy-host-service/api` only. Allowlist row P19 is cut. The daemon behaves as before.
- The interface gained the Coder ports and a `gh` port; the host-session service moved to agent launch; the suites
  over a real `sshd` are in a new tests-only part, `tddy-agent-launch/whole/wiring-tests`.
- `SessionAccountAccess` is given its `gh`. `tddy-daemon-rpc` names the one it used to get by default.
- Hand moves (operator, 2027-01-02). The Coder and `gh` port types, one service and nine test files.

## Left of node 24b

| Node | Row | After |
|---|---|---|
| 24d | P295 `tddy-session-lifecycle` | this change. `installs.askpass` becomes the two asker traits; the `gh` port goes through the builders |
| 24e | P138 `tddy-daemon-rpc` | this change, 24d |
