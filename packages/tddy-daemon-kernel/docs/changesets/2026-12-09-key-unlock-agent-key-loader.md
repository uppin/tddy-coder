# 2026-12-09 — The ssh_keys config block

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

`SshKeysConfig { agent_lifetime_seconds }` as `DaemonConfig.ssh_keys`: plain seconds, read
here, meant in `tddy-ssh-key`'s `KeyLifetime::from_config_seconds` (eight hours unset). A
value that is not a whole number of seconds fails the config load, naming the setting.
