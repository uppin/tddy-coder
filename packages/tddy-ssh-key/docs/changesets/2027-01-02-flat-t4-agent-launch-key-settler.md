# 2027-01-02 — The loader fills the key-settling port

**Type:** Refactor (#1740, `#flat-t4` 75b)

- `SshKeyLoader` implements `KeySettler` over `settle_key_for_ssh_host`.
- `a_session_that_forwards_the_operators_agent_is_not_asked_about_its_key` came here from `tddy-agent-launch`.
