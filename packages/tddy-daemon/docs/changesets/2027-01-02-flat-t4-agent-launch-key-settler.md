# 2027-01-02 — The daemon gives the session host the key loader

**Type:** Refactor (#1740, `#flat-t4` 75b)

- `runtime/mount_host.rs` installs `tddy_ssh_key::SshKeyLoader` on the session host.
