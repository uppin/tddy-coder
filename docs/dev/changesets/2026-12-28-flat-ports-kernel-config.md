# 2026-12-28 — Daemon config as a value library, the kernel's values and traits as an `:api`

**Type:** Refactor

Node p2 of the `#flat-ports` tranche of the flat-dependency migration ([flat-dependencies.md](../guides/flat-dependencies.md)).

## What changed

- **`tddy-daemon-kernel-config`** (`packages/tddy-daemon-kernel/config/`, flat class `library`) — a new value library holding `DaemonConfig` and every section under it, the `LiveUsers` holder, first-login enrolment and the `users.yaml` reader. `DaemonConfig::load_on` takes the filesystem port and the mapping file's source as arguments; the library reads no process environment and names no deep type.
- **`tddy-daemon-kernel/api`** (`packages/tddy-daemon-kernel/api/`) — a new `:api` target holding the kernel's values and port traits: `SessionCaller`, `CallerPrincipal`, the resolver aliases, `HOST_DOCUMENT_FRAME_BYTES`, `trim_to_option`, `agent_notification_limits`, `notification_markdown`, `RpcActivity`, and the `HeldSessions` / `OperatorChannel` / `UserScopedService` traits. The kernel re-exports both parts, so no caller inside the daemon changed path.
- **`tddy-log-config`** (`packages/tddy-log/config/`, flat class `library`) — `LogConfig` and the selectors, policies, outputs and rotation settings it names moved out of `log_backend.rs` so a config that names a `log:` section needs no dependency on the log sink. `tddy-log` re-exports every name at its old path.
- **Six deep callers re-pointed**: `tddy-daemon-auth`, `tddy-demo-vm-service`, `tddy-model-registry`, `tddy-screen-sharing`, `tddy-telegram` and `tddy-tool-engine` now depend on the config library, the kernel `:api`, or both — never on the kernel implementation. No behaviour changed; the callers over the 10,000-line bound (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-tool-engine`) took only parameter, type and `use` changes with no net growth.
- **Allowlist rows cut**: P102, P166, P210, P236, P349 and P366 — each deleted from `tools/flat-dependencies/allowlist.json` and from `MAY_STAY` in `tools/flat-dependencies/guard_test.py`, in the same commit as the edge's cut. `guard_test` is the acceptance test that went red on the contract commit and green when every edge was cut; `lines_test` stayed green throughout. The current rows are the record in `allowlist.json` and `MAY_STAY` — this entry carries no counts, per the guide's own rule.
- The kernel's free functions `sandbox_cgroup_config`, `agent_warmup_options` and `toolchain()` keep the config library free of the consuming crates' types; `telegram-control` gained the moved mode-gate acceptance test (`tests/telegram_mode_gate_acceptance.rs`) that crosses the Telegram line rule and the kernel's operator-channel gate.
