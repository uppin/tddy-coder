# Systemd install (`./install --systemd`)

The repo root **`./install`** script installs **`tddy-supervisor`**, **`tddy-daemon`**, **`tddy-coder`**, **`tddy-tools`**, and the native **`codex-acp`** binary (from **`@zed-industries/codex-acp`** after **`./dev bun install`**) as a systemd service: copies release binaries, installs **`codex-acp`** into the same bin directory, installs the production config templates when missing, writes **`tddy-supervisor.service`** and **`tddy-supervisor.socket`**, copies the **tddy-web** static bundle when present, and runs **`systemctl`** enable/start (unless disabled for tests).

**The installed unit is the supervisor, not the daemon.** **`tddy-supervisor`** is the only systemd unit and the only root process: it starts **`tddy-daemon`** as an unprivileged managed child declared in **`supervisor.yaml`**, and brokers the operations that need privilege (cgroup v2 scopes, spawning sessions as other OS users, sandbox namespace/mount setup). No **`tddy-daemon.service`** is installed — a second unit would start the daemon twice — and an inherited **`tddy-daemon.socket`** and **`tddy-daemon.service`** are stopped, disabled and **masked** on upgrade (socket first; see [Behavior notes](#behavior-notes)). For a deployment with no supervisor, see **[docs/dev/tddy-daemon.service.example](../../dev/tddy-daemon.service.example)**.

## Usage

```bash
sudo ./install --systemd           # download the GitHub release binaries, then install (the default)
sudo ./install --systemd --from-build # install from this checkout's ./target/release binaries
sudo ./install --systemd --build # run ./release first, then install (implies --from-build)
sudo ./install --systemd --update-systemd-unit # also rewrite the unit files from this script's templates
```

- Requires **root** unless **`INSTALL_NO_SYSTEMCTL=1`** (test/CI harness).
- By default the binaries and the web bundle are downloaded from this repository's GitHub
  release — the rolling **`snapshot`** pre-release CI publishes from green master — verified
  against its **`SHA256SUMS`** and staged in a temp directory removed when install exits.
  The repo comes from **`INSTALL_GITHUB_REPO`**, else this checkout's GitHub origin, else
  `uppin/tddy-coder`; the tag from **`INSTALL_RELEASE_TAG`** (default `snapshot`). Download is
  via **`gh release download`** when `gh` is present, else `curl`. Linux only (x86_64/arm64):
  on a platform with no published binary (macOS, another OS, another CPU) install exits 1
  before downloading or writing anything, with
  `error: no GitHub release binary available for this platform (<os>/<arch>)` plus help text
  naming the exact `./install … --from-build --build` and `./install … --from-build`
  commands for that mode. **`INSTALL_RELEASE_DIR`** points at an
  already-extracted release (binaries flat, web bundle under `web/`) instead of downloading —
  the offline/test seam — and is an error together with `--from-build`.
- With **`--from-build`**, release binaries must exist under **`target/release/`** (use
  **`--build`** or run **`./release`** first).
- **`./release`** (and so **`--build`**) builds with Bazel: it needs **bazelisk** or **bazel** on
  `/usr/local/bin` or `/usr/bin`, and no nix. Under `sudo`, the caller's `TDDY_BAZEL` is not passed
  on. See [the Bazel guide](../../dev/guides/bazel.md).
- Web dashboard: the downloaded **`tddy-web-snapshot.tar.gz`** is what a default install copies;
  with `--from-build`, **`./release`** builds **`packages/tddy-web/dist`** alongside the binaries.
  With **`--headless`** no bundle is required, downloaded or copied.
- **Codex ACP:** run **`./dev bun install`** from the repo root so **`node_modules/@zed-industries/codex-acp-<os>-<arch>/bin/codex-acp`** exists; **`./install`** copies it to **`$INSTALL_BIN_DIR/codex-acp`**.

### Flags

| Flag | Purpose |
|------|---------|
| `--systemd` | Required. Install binaries, config templates and unit files; enable+start the service. |
| `--from-build` | Install from this checkout's build (`target/release` + `packages/tddy-web/dist`) instead of downloading the GitHub release. |
| `--build` | Run `./release` before copying binaries (with `--headless`, `./release --headless`); implies `--from-build`. |
| `--user` | Per-user install (`systemctl --user`, XDG paths, no supervisor, no root). |
| `--headless` | Do not require or ship the **tddy-web** bundle (daemon still serves `/rpc` + `/api/config`); with `--build` it is forwarded to `./release`, so no bundle is built either. |
| `--update-systemd-unit` | Replace an existing unit file; default preserves an existing file so local edits (e.g. **Delegate=**) are kept. A host installed before the supervisor existed has no `tddy-supervisor.*` unit, so it gets one without this flag — it is only needed to pull template changes (e.g. `Conflicts=`, `ListenStream=`) into a host that already has them. |

## Paths and defaults

| Artifact | Default | Override |
|----------|---------|----------|
| Binaries | `$INSTALL_PREFIX/bin` | `INSTALL_BIN_DIR` or `INSTALL_PREFIX` |
| Supervisor config | `$INSTALL_CONFIG_DIR/supervisor.yaml` | `INSTALL_CONFIG_DIR` (default `/etc/tddy`) |
| Daemon config | `$INSTALL_CONFIG_DIR/daemon.yaml` | `INSTALL_CONFIG_DIR` (default `/etc/tddy`) |
| Unit file | `$INSTALL_SYSTEMD_DIR/tddy-supervisor.service` | `INSTALL_SYSTEMD_DIR` |
| Socket unit | `$INSTALL_SYSTEMD_DIR/tddy-supervisor.socket` | `INSTALL_SYSTEMD_DIR` |
| Supervisor socket | `/run/tddy-supervisor.sock` (root:`tddy-clients`, 0660) | `INSTALL_SUPERVISOR_SOCKET_PATH` |
| Daemon client socket | `/run/tddy-daemon.sock` (root:`tddy-clients`, 0660) | `INSTALL_DAEMON_SOCKET_PATH` |
| Web static files | `$INSTALL_PREFIX/share/tddy/web` | `INSTALL_WEB_BUNDLE_DIR` |

Both configs are installed from their **`*.yaml.production`** templates only when the target file is absent (existing config is never overwritten; the one change install makes to an existing **`daemon.yaml`** is removing an obsolete **`supervisor:`** block). Every generated file — both configs, both unit files and the AppArmor profile — is rendered to a temporary file next to its destination and moved into place only once the whole content exists, so a failed render leaves the previous file untouched instead of a 0-byte one that the "never overwrite" rule would then preserve forever. Placeholder values are substituted literally (no **`sed`**): a path containing **`#`** or **`&`** renders verbatim, and a value spanning more than one line is refused before anything is written. An operator **`daemon.yaml`** lists **`allowed_tools`** and **`allowed_agents`** so the web connection screen receives tool and backend options from the daemon over RPC (see **`ListTools`** / **`ListAgents`** in [connection-service.md](../../../packages/tddy-daemon/docs/connection-service.md)). Optional **`telegram`** (bot token, chat ids, enabled flag) for session status notifications is documented in [telegram-notifications.md](telegram-notifications.md).

**`supervisor.yaml`** is the whole privilege surface of the host. Its **`spawn_policy`** is rendered live, with **`exec_roots`** naming the install bin dir (everything install put there, the **`tddy-git-clone`** clone helper included) plus the one file each of **`git`**, **`ssh-add`**, **`ssh-keygen`** and **`sh`** resolves to on the install host — never the directory any of them lives in — and **`{ path: /nix/store, trusted_prefix: true }`** only when git resolves under `/nix/store`; no git on `PATH` fails the render. A binary the daemon must run from outside the bin dir (a coding-agent harness such as `opencode`) is an operator entry: add its resolved file to `exec_roots` (see [tddy-supervisor.md § Exec roots](../supervisor/tddy-supervisor.md#exec-roots)). There is no env key list: the daemon's environment passes whole but for loader variables. The **`cgroup`** ceilings are deliberately empty. The template names no coding agent and documents each field inline. On an existing **`supervisor.yaml`**, install adds the resolved **`sh`** file to **`exec_roots`** when it is not already named, and migrates the obsolete **`allowed_tool_paths`** / **`allowed_relay_tool_paths`** once into **`exec_roots`** file entries and drops **`allowed_env_keys`** — the supervisor refuses all three at load. Both configs and the config directory are root-owned and never writable by group or other — re-asserted on every run, including for a file that was preserved, so a host installed under a permissive **`umask`** is repaired by installing again.

**`daemon.yaml`** names no supervisor. **`tddy-supervisor`** tells the daemon its socket through the environment (**`TDDY_SUPERVISOR_SOCKET`**) when it starts it, so the daemon needs no config key for it (the daemon removes the variable from its own environment at startup, so processes it spawns itself do not inherit it): while that variable is set, session spawning and repo cloning are delegated over that socket, and an unreachable or refusing supervisor **fails the operation** rather than falling back to spawning as the daemon user. A **`supervisor:`** block from an earlier install is obsolete, and the daemon refuses to start while one is present. On upgrade, **`./install`** removes it from an existing **`daemon.yaml`** in both system and **`--user`** mode, prints ``removed the obsolete `supervisor:` block from <path>``, and keeps every other line the operator wrote. **`daemon.yaml`** carries no `users:` mapping either: it lives in **`users.yaml`** beside it, and a `users:` key fails the daemon's load naming that file (install migrates it once — see [Behavior notes](#behavior-notes)). Under the supervisor the daemon reads the `users.yaml` it is told in **`TDDY_USERS_FILE`**, refusing one that is not root-owned or that group or others could write, and never writes it. ⚠️ **Sandbox, claude-cli, cursor-cli and PTY sessions still spawn from the daemon** and therefore still run as the daemon user on a supervised host — see the tddy-supervisor follow-ups in **`docs/dev/TODO.md`**.

### Removed `daemon.yaml` sections

**`claude_cli:`**, **`cursor_cli:`** and **`cli_harnesses:`** are not `daemon.yaml` sections; the daemon refuses to start while one is present, with an error naming the tool file that replaces it (`<tddyhome>/tools/<id>.yaml`, an override of the built-in spec) and where each field went: `binary_path` → `binary.command`; `claude_home_dir` / `cursor_home_dir` → `home.key`; `fullscreen` → `run.env`; `answer_wait_secs` → `coding_agent.answer_wait_secs`; `tddy_tools_path` → `binary.command` in `tools/tddy-tools.yaml`; `daemon_url` → `listen.advertise_url` in `daemon.yaml`. A `cli_harnesses.<type>` entry names the tool its session type runs (`opencode-cli` → `opencode`). A binary's environment variable (the spec's `binary.env`, e.g. **`TDDY_MUSE_CLI`**, **`TDDY_WARP_CLI`**) still names the binary. The answer wait is declared in the spec but the daemon's hook timeout and `AwaitQuestionAnswer` wait use the 120 s default. See [Declared tools](../../../packages/tddy-actions/docs/declared-tools.md) for the override rule.

The generated unit uses **`ExecStart`** pointing at the resolved **`tddy-supervisor`** binary and **`supervisor.yaml`** path. For a commented manual template, see **[docs/dev/tddy-supervisor.service.example](../../dev/tddy-supervisor.service.example)**.

## Environment variables

| Variable | Purpose |
|----------|---------|
| `INSTALL_PREFIX` | Base prefix (default `/usr/local`). |
| `INSTALL_BIN_DIR` | Binary destination (default `$INSTALL_PREFIX/bin`). |
| `INSTALL_CONFIG_DIR` | Config directory (default `/etc/tddy`). |
| `INSTALL_SYSTEMD_DIR` | systemd unit directory (default `/etc/systemd/system`). |
| `INSTALL_WEB_BUNDLE_DIR` | Web bundle directory (default `$INSTALL_PREFIX/share/tddy/web`). |
| `INSTALL_SUPERVISOR_SOCKET_PATH` | Where **`tddy-supervisor.socket`** creates the privileged RPC socket (default **`/run/tddy-supervisor.sock`**). Written into `supervisor.yaml` and the socket unit, so both always agree. The daemon is not given this path in `daemon.yaml`: `tddy-supervisor` passes it in the daemon's environment (`TDDY_SUPERVISOR_SOCKET`). |
| `INSTALL_DAEMON_SOCKET_PATH` | Where the supervisor binds the **daemon's** client-facing ConnectionService socket (default **`/run/tddy-daemon.sock`**). Substituted into both the `socket:` block of the `tddy-daemon` service in `supervisor.yaml` and `local.socket_path` in `daemon.yaml`, so the two cannot drift. The supervisor binds it as root before the daemon starts and passes the listener as fd 3 — replacing what `tddy-daemon.socket` used to do, since an unprivileged child cannot bind in `/run`. |
| `INSTALL_NO_SYSTEMCTL=1` | Skip the root check and every action needing root: all **`systemctl`** calls (reload, enable/restart, masking the legacy units, the *is-active* verification), **`groupadd`/`useradd`/`usermod`**, the daemon log + state directories and their **`chown`**, and the AppArmor profile. ⚠️ It **redirects nothing**: binaries, the web bundle, both configs and both unit files are still written to the four `INSTALL_*_DIR` destinations, so a test install must override all four as well. |
| `INSTALL_DAEMON_USER` | Seeds the daemon service's `user:` in a **freshly created** `supervisor.yaml` (default **`tddy`**). Once `supervisor.yaml` exists it is the authority: an upgrade reads the service's `user:` back and creates/chowns for *that* account, and an `INSTALL_DAEMON_USER` that disagrees with the config is an error, never a silent winner. **`root`** is rejected (from the env var or the config alike): the supervisor refuses a root-run managed service at config load, and multi-user session spawning is the supervisor's job (the OS users `users.yaml` maps). |
| `INSTALL_DAEMON_GROUP` | Seeds the daemon service's `group:` in a freshly created `supervisor.yaml` (default: same as `INSTALL_DAEMON_USER`). Same authority rule as `INSTALL_DAEMON_USER`: on an upgrade the config's `group:` is read back, and a disagreeing env var is an error. |
| `INSTALL_SOCKET_GROUP` | Group granted access to the supervisor socket (default **`tddy-clients`**); the daemon user is added to it. Membership only gets a client as far as `connect()` — each request is authorized by `SO_PEERCRED`. |
| `INSTALL_APPARMOR_DIR` | Directory the `tddy-daemon` AppArmor profile is written to (default **`/etc/apparmor.d`**). |

## Behavior notes

- **Binaries** **`tddy-*`** are copied from the downloaded GitHub release by default, or from **`target/release/`** with `--from-build` (overwritten on each install). **`codex-acp`** is copied from **`node_modules/.../bin/codex-acp`** (same **`INSTALL_BIN_DIR`**).
- **Config** is skipped if **`supervisor.yaml`** / **`daemon.yaml`** already exists (each independently). Because substitution only happens for a file this run *creates*, changing **`INSTALL_DAEMON_SOCKET_PATH`** or **`INSTALL_SUPERVISOR_SOCKET_PATH`** on a later run rewrites nothing — install re-reads the files it kept and **warns** for every one that does not name the resolved path (it cannot fix them without overwriting operator config). The socket path the daemon dials is not one of those checks, because `daemon.yaml` does not carry it.
- **User mapping (`users.yaml`)** — the GitHub → OS-user mapping lives in **`$INSTALL_CONFIG_DIR/users.yaml`**, beside the configs, in system and `--user` mode alike; a missing one is an error for the supervisor and the daemon, so every run makes sure it exists. A freshly created `supervisor.yaml` names it in its top-level `users: {file: <config dir>/users.yaml, sockets_dir: /run/tddy-users}` block and sets **`serves_users: true`** on the `tddy-daemon` service, so the supervisor makes one daemon socket per mapped OS user and restarts the daemon on a saved edit (see [tddy-supervisor § The user mapping](../supervisor/tddy-supervisor.md#the-user-mapping-usersyaml)). Install declares **no** per-user sockets in `supervisor.yaml`. **One-time migration**, every run, idempotent: an existing `daemon.yaml` `users:` block is moved into `users.yaml` (written only when `users.yaml` is missing or maps nobody yet — one that already maps somebody is the operator's and is never overwritten) and the block is dropped from `daemon.yaml`; `spawn_policy.allowed_session_users`, `host_sockets:` and `agent_tool_sockets:` are dropped from `supervisor.yaml`, keeping every other line and the file's mode and owner. Each step prints what it moved or removed; a second run changes nothing. When no `users.yaml` exists afterwards, install writes an empty one (`[]`, mode **`0644`**) and says to map a login there. After the migration, any of those old keys is a load error naming `users.yaml`.
- **Unit file** behavior depends on **`--update-systemd-unit`** (see [Flags](#flags)), for both the service and the socket unit. The AppArmor profile is guarded the same way: an existing one is kept, so operator edits survive a reinstall.
- **Legacy daemon unit** — an inherited **`tddy-daemon.socket`** and then **`tddy-daemon.service`** are stopped, disabled and **masked**. The order matters: stopping the service does not stop the socket it is activated from, and that socket listens on the very path the supervisor is about to bind, so a `connect()` in between would re-launch the legacy daemon onto the daemon's web port and token storage. Masking (not just `disable`) is what survives a `systemctl preset-all` or a package upgrade re-adding the symlink. `./install` never deletes an operator's files, so when the legacy unit file *is* `$INSTALL_SYSTEMD_DIR/tddy-daemon.service` the mask cannot be created there — install reports that with the manual remedy (move the file aside) instead of forcing it. The supervisor unit also carries **`Conflicts=tddy-daemon.service tddy-daemon.socket`** as a backstop.
- **`systemctl daemon-reload`**, **enable**, and **start** run after files are installed when **`INSTALL_NO_SYSTEMCTL`** is unset. The socket unit is started first so the listening fd exists before the supervisor adopts it.
- **Start is verified, not assumed** — `Type=simple` makes `systemctl restart` return as soon as fork/exec succeeds, so a supervisor that rejects its config and exits a millisecond later would look healthy. Install samples `systemctl is-active tddy-supervisor` five times a second apart and **fails** if it is ever not `active` (a crash loop reports `activating`/`failed`), dumping `systemctl status` and the last journal lines. This matters most on upgrade: the legacy unit is already disarmed by then, so a crash loop means nothing is serving.
- **AppArmor load is best-effort** — a missing **or failing** `apparmor_parser -r` (a host with no AppArmor LSM) is a warning; it must not abort an otherwise complete install before the units are enabled.
- **Daemon state** — both `/var/log/tddy-daemon` and the `auth_storage` directory `/var/lib/tddy/auth` itself are created and chowned to the daemon service's account (the `auth` directory at mode `0700`) — the account `supervisor.yaml`'s `tddy-daemon` service declares, read back from an existing config on an upgrade. The daemon refuses to start when `auth_storage` is unwritable, so creating only its parent left a fresh host crash-looping.

## Spawn worker (unsupervised hosts)

With `--user` (and in Tddy Desktop) there is no supervisor, so the daemon starts sessions and clones
repositories through a worker process it forks before its async runtime starts. The worker serves
requests concurrently: a session start requested while a clone is running completes without waiting for
the clone, each request receives only its own result, and a clone reports its `git` pid as soon as it is
running. If the worker exits, every pending request fails at once with an error naming the worker's pid;
the worker is not restarted. Implementation: [tddy-spawn — the spawn worker](../../../packages/tddy-spawn/docs/spawn-worker.md).

## One root process (privilege boundary)

The unit runs **`tddy-supervisor`** as root; everything network-facing runs unprivileged:

- **Unit** — **`User=root`** / **`Group=root`** / **`Delegate=yes`** (a writable cgroup v2 subtree the supervisor carves per-session scopes out of) / **`KillMode=mixed`** + **`TimeoutStopSec=70`** (the supervisor gets SIGTERM alone so it can forward it to its children within `shutdown_grace_secs`; survivors are SIGKILLed cgroup-wide, so no session outlives the unit).
- **Daemon as a child** — **`supervisor.yaml`** declares `tddy-daemon` with **`user: tddy`**, its config path, and a restart policy (backoff, retry ceiling, stability threshold). The daemon needs no `Delegate=` and no AppArmor userns grant of its own; the supervisor owns both.
- **Service user** — the daemon runs as the account `supervisor.yaml`'s `tddy-daemon` service declares (`user:`/`group:`). `./install` creates that system user/group when missing (`useradd --system`) and adds it to `INSTALL_SOCKET_GROUP` so the daemon can open the supervisor socket; on an upgrade the identity is read back from the preserved config, so editing the config's `user:` and re-running install moves the daemon's directories to the new account. The env vars only seed a fresh install — they are not a second authority.
- **Directory ownership** — the daemon log dir, the state dir and the `auth_storage` dir are `chown`ed to the account the supervisor config declares (read back from an existing `supervisor.yaml` on an upgrade; a config without a usable `user:`/`group:` is refused, never defaulted); the config dir, the unit dir and everything install generates in them stay root-owned and not group/other-writable (a writable `supervisor.yaml` is the policy the root broker enforces; a writable unit is an `ExecStart=` anyone can rewrite). The web bundle is copied with `--no-preserve=ownership` so the *build* user does not end up owning the JavaScript the daemon serves.
- **Socket** — **`tddy-supervisor.socket`** creates the RPC socket as root with group access at mode 0660 and passes the fd, so nothing binds in `/run` at runtime. Peer credentials (`SO_PEERCRED`) authorize every request against the uids of declared services.
- **Privilege-drop ordering** — for a sandbox the supervisor drops to the target uid/gid **before** `unshare(CLONE_NEWUSER)`, so the user namespace is owned by the unprivileged target user exactly as on an unsupervised host. Root is used only to choose the uid and write the cgroup scope.
- **AppArmor profile** — still rendered from `packages/tddy-daemon/apparmor/tddy-daemon` (binary path substituted), written to `INSTALL_APPARMOR_DIR` **when absent** (an existing profile is kept) and loaded with `apparmor_parser -r`. No installed unit references `AppArmorProfile=` anymore: the profile attaches by binary path under `flags=(unconfined)`, grants only `userns`, and covers the jails the daemon still builds itself. A missing **or failing** `apparmor_parser` is a warning, not a hard error.
- **Runtime cgroup base** — nothing is hardcoded: the base is derived from `/proc/self/cgroup` at runtime (the unit's `Delegate=yes` subtree), overridable via the commented `cgroup.base_override` in `supervisor.yaml.production`.

Because a unit is only overwritten when `--update-systemd-unit` is passed, a host that already has a hand-edited `tddy-supervisor.service`/`.socket` keeps it as-is and needs that flag to pick up template changes. A host installed *before* the supervisor existed has no such file, so it gets both units on the first supervised install; its `tddy-daemon.service` is a different file name and is disarmed rather than replaced.

## Verification and tests

- Automated: **`packages/tddy-e2e/scripts`** — **`install_contract`** (static checks, including the ones `INSTALL_NO_SYSTEMCTL=1` cannot reach: legacy-unit disarm order and masking, the *is-active* verification, the AppArmor guard, and that no generated file is written by a truncating redirect), **`tests/install_script.rs`** and, in **`packages/tddy-e2e/install-config`**, **`tests/install_supervisor.rs`** (temp tree, **`INSTALL_NO_SYSTEMCTL=1`** — placeholder rendering including `#`/`&` values, socket-path agreement, file modes, preserve behavior, and the user mapping: the one-time `daemon.yaml` `users:` → `users.yaml` migration with the old `supervisor.yaml` keys dropped, idempotent on re-run, and a fresh install's `users:` block, `serves_users`, no per-user socket declarations and an empty `users.yaml` at `0644`).
- **Operator smoke (optional):** run **`sudo ./install --systemd`** on a target host and confirm **`systemctl status tddy-supervisor`** shows the unit as root with `tddy-daemon` as an unprivileged child, before production rollout.

## Related

- Root **[AGENTS.md](../../../AGENTS.md)** — scripts table and install overview.
- **[changelog](changelog/)** — daemon product changelog.
