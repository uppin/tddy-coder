# tddy-daemon-kernel-config

Flat-dependency class: `library`.

The daemon's configuration as a value library: `DaemonConfig` and every section under it (`listen`, `livekit`, `github`, `telegram`, `screen_sharing`, …), the shared `users:` holder `LiveUsers`, first-login enrolment, and the `users.yaml` reader. Loading goes through the filesystem port with the mapping file this deployment reads handed in as an argument — `DaemonConfig::load_on` reads `users.yaml` beside the config, `DaemonConfig::load_with_users_on` takes the source.

The crate reads no process environment and names no deep type: the `TDDY_*` override layers, the socket path's `XDG_RUNTIME_DIR` fallback, and the config-to-crate mappings (`sandbox_cgroup_config`, `agent_warmup_options`) stay in `tddy-daemon-kernel`, which re-exports this library through its `config` module so every `crate::config::` path in the daemon and its subsystems keeps resolving.

`toolchain::TddyToolchain` is the value naming the directory of this deployment's tddy binaries, with the pure rule that picks it (`resolve_from`). The environment variable, the running executable and the current directory it is fed are read by `tddy_spawn::toolchain`.

`livekit_creds::LiveKitCreds` is what a spawned process is given to reach LiveKit, with the pure readings of the config that make it (`livekit_creds_from_config`, `livekit_spawn_daemon_instance_id`).
