# 2027-01-02 — The session host is given what settles an SSH key

**Type:** Refactor (#1740, `#flat-t4` 75b)

- `DaemonSessionHost::with_key_settler` installs the `KeySettler` agent launch and the session's `ssh-key` handler use.
- A host given none refuses every settle with `UNAVAILABLE: ... this host was given nothing that settles SSH keys`.
