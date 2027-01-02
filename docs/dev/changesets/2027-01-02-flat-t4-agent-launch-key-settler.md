# 2027-01-02 — Agent launch is given what settles an SSH key

**Type:** Refactor (#1740, `#flat-t4` 75b)

- `tddy-agent-launch` names `tddy-ssh-key/api` and the library `tddy-ssh-key/login-run` only. Allowlist row P31 is cut.
  The wired daemon behaves as before.
- Agent launch settles keys through the `KeySettler` port. `tddy_ssh_key::SshKeyLoader` fills it; the daemon gives it to
  the session host (`with_key_settler`), which gives it to agent launch. A host given none refuses by name.
- Five suites that run the real loader are in `tddy-agent-launch/whole/wiring-tests`; one unit test moved to
  `tddy-ssh-key`.
- Hand moves (operator, 2027-01-02). Five test files and one fixture directory.

## Left of node 75

P13 (`tddy-agent-launch` to `tddy-daemon-kernel`) is a change of its own (75c): path-only uses, `privilege_drop`,
`UserDirs`, `AgentActivity`, the agent-tool socket binder and `os_user_resolution`.
