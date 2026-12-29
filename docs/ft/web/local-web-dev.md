# Local web development (`./web-dev`)

## Summary

The repo root script **`./web-dev`** starts **`tddy-daemon`** (RPC backend) and the **`tddy-web`** Vite dev server. The browser app talks to the daemon over the Vite dev proxy (`/rpc` → daemon HTTP port).

**Tddy Desktop (Electrobun):** **`bun run desktop:dev`** runs Vite plus the desktop shell. The embedded daemon defaults to repo-root **`dev.desktop.yaml`** when **`TDDY_DAEMON_CONFIG`** is unset (same shape as **`dev.daemon.yaml`**). Repo-root **`.env`** is loaded first (same “do not override existing env” rule as **`./web-dev`**); daemon env overrides still apply. See [packages/tddy-desktop/README.md](../../../packages/tddy-desktop/README.md).

The dev servers run with bun from the files in the checkout, after `bun install`. Bazel is what builds and tests the
web packages: `scripts/bazel-run.sh test //packages/tddy-ui-web:unit` runs one package's unit tests.

## Flags

`./web-dev` builds Rust with Bazel (`scripts/bazel-bins.sh`; see the [Bazel guide](../../dev/guides/bazel.md#tests-and-launchers)) and copies each binary into `target/debug`; the daemon and Vite run in the nix dev shell.

`./web-dev` consumes the flags below itself; **every other argument is passed through to `tddy-daemon`** (`-c`, `--github-stub`, …). `./desktop-dev` — the Tddy Desktop counterpart — takes the same `--build` and `--resolve-private-repo`, and passes the rest to the application binary.

| Flag | What it does |
|------|--------------|
| `--headless` | Start the daemon/worker backend only: no Vite dev server, and no web bundle needed. |
| `--build` | Build **every binary the running stack can invoke**, not just the one process the script launches: the **`dev`** set of **`bazel/binaries.tsv`** (`tddy-coder`, `tddy-tools`, `tddy-sandbox-runner`, `tddy-index-daemon`, `tddy-remote-git-repo`, `tddy-askpass`, `tddy-session-sync`, `tddy-git-clone`, `tddy-ios-emulator`). Each is resolved at runtime as a **sibling of the daemon binary**, then as a bare name on `PATH`, **with no existence check** — so without this flag a missing or stale one is never a build error: it surfaces later as a session that will not start, or as a dev run silently driving whatever `./install` last put on `PATH`. `BUILD_TARGETS` still names the launcher's own backend (`tddy-daemon`) and is built with it. |
| `--resolve-private-repo` | Install the JS dependencies through the **local private npm registry** instead of the public one, by delegating to `bun run local-registry-install` (lock resolution via `scripts/resolve-local-lock.ts`, then a registry-pinned `scripts/local-bun-install.sh`). Set **`LOCAL_REGISTRY_URL`** to override the registry. Opt-in rather than automatic because it rewrites `node_modules` and `bun.lock` resolution for the whole workspace. |

The `dev` set is the single source for that list, shared by both launchers. `packages/tddy-e2e/scripts/tests/dev_runtime_binaries.rs` fails if it stops covering every binary `install` ships as a daemon sibling (`DESKTOP_BINARIES`).

## Hot reload (HMR) — use the Vite URL

`./web-dev` runs **two HTTP servers**:

| Port | Process | What it serves |
|------|---------|----------------|
| **`VITE_PORT`** — the checkout's own port (see [Ports and cleanup](#ports-and-cleanup)) unless pinned by `VITE_PORT` or a port in `VITE_URL` | Vite | Dev modules, **HMR**, proxies `/rpc` and `/api` to the daemon |
| **`DAEMON_PORT`** — the checkout's own port unless set; written into the daemon's temp config over `listen.web_port` | `tddy-daemon` | **`web_bundle_path`** — usually `packages/tddy-web/dist` from the **last `bun run build`** |

Both ports are printed at startup. **For live edits to React/TS in `packages/tddy-web`, open the Vite URL** (`=== VITE_URL=… ===`). If you open the daemon URL instead, the browser loads the **production bundle** from `dist/`; changes to source files will not appear until you rebuild, and there is **no** Vite HMR.

The dev overlay **`HMR: N`** (bottom-left) only increments when the Vite client is active; if you never see it, you are not on the dev server.

## Flow

1. **Daemon binary**: every run builds `BUILD_TARGETS` (default `tddy-daemon`; binary names of `bazel/binaries.tsv`, or Cargo packages) with Bazel, stages them into `target/debug` and starts `target/debug/tddy-daemon`. A failed build starts nothing. In a snapshot-mode worktree nothing is built and the daemon comes from the snapshot cache.
2. **Config file**: `DAEMON_CONFIG` selects the YAML path; when unset, the script uses **`dev.daemon.yaml`** at the repo root. The script variable holding that path is named `CONFIG` in the shell; the generic `CONFIG` key from `.env` does **not** supply this path—set **`DAEMON_CONFIG`** for a custom file. That YAML defines **`allowed_tools`** (connection screen **Tool** dropdown via **`ListTools`**) and **`allowed_agents`** (connection screen **Backend** dropdown via **`ListAgents`**); see [Web terminal — Connection screen](web-terminal.md#daemon-mode-connection-screen-project-centric).
3. **Temp config**: A copy of the YAML is written into a per-run directory (`mktemp -d`) with `CURRENT_USER` replaced by the login name (`sed` with `|` delimiters), and a **`users.yaml`** is rendered beside it — the daemon reads its GitHub → OS-user mapping there, never from the config, and refuses to start without one. It maps `testuser` to `$USER` (and `uppin` to `mantasi`). The daemon receives `-c` pointing at the copy; the whole directory is removed on exit, so no run reads another's mapping.
4. **Extra CLI**: Arguments after the script name pass through to `tddy-daemon`. If both the script and the user pass `-c`, the daemon receives two `-c` arguments; the effective config follows daemon rules. The Vite proxy targets this run's **`DAEMON_PORT`** — the port written into the temp config in step 3 — not a port from a second `-c` on the command line.
5. **LiveKit**: after the build and before the daemon, `web-dev` brings up this run's LiveKit (see [LiveKit](#livekit)) and exports its `LIVEKIT_*` overrides for the daemon. Its port block is drawn clear of this run's daemon and Vite ports.
6. **Vite**: After the daemon answers HTTP **200** on **`GET /api/config`** (not `GET /` — the static bundle under **`web_bundle_path`** may be missing until you run **`bun run build`**), the script starts Vite under `./dev` with `DAEMON_PORT` set for the proxy. A daemon that exits before answering ends the wait at once, as an error; one that runs but never answers is an error after 90s.

## Environment (common)

| Variable | Role |
|----------|------|
| `DAEMON_CONFIG` | Path to daemon YAML (default `dev.daemon.yaml` at repo root) |
| `WEB_HOST` | **Bind address** for Vite only (default `127.0.0.1`; `0.0.0.0` = all interfaces). Not the URL you type in the browser. |
| `VITE_PORT` | Vite port. Default: the checkout's own port in 49152–65535, unless `VITE_URL` names a port |
| `DAEMON_PORT` | Daemon port. Default: the checkout's own port in 49152–65535 |
| `VITE_URL` | **Public app origin** — OAuth, `import.meta.env.VITE_URL`, and what you open in the browser. Default `http://127.0.0.1:<VITE_PORT>`. For LAN: `VITE_URL=http://<your-lan-ip>:5173` (same host/port you use to load the app). `web-dev` sets `WEB_PUBLIC_URL=$VITE_URL` for `tddy-daemon`; do not point `WEB_PUBLIC_URL` at the daemon port for frontend dev. |
| LiveKit | **Started by `web-dev` in Docker by default**; see [LiveKit](#livekit) |
| GitHub, Telegram | See `web-dev` script header (`GITHUB_*`, `TDDY_TELEGRAM_*`); Telegram details in [telegram-notifications.md](../daemon/telegram-notifications.md) |

## LiveKit

`web-dev` always decides which LiveKit the daemon uses; the daemon YAML does not.

- **Default: its own container.** With no LiveKit credentials in `.env` or the environment,
  `web-dev` starts a container of the pinned image (`.config/livekit-server.image`) in `--dev` mode,
  on a random port block in 49152–65535 published 1:1 (LiveKit puts its ports in ICE candidates, so
  a remapped port would be unreachable for media). A block Docker reports as taken is replaced by
  another. The container is removed on every exit, error exits included.
- **Reuse: only with complete credentials.** When `.env` (or the environment) sets all of
  `LIVEKIT_URL` (or `LIVEKIT_PUBLIC_URL`), `LIVEKIT_API_KEY` and `LIVEKIT_API_SECRET`, that server is
  used and no container is started. It must answer at startup: an unreachable one is an error,
  never a fall back to Docker. A partial set is an error naming the missing variables.
- **A `livekit:` block in `DAEMON_CONFIG` is overridden.** The daemon reads the exported `LIVEKIT_*`
  variables as overrides of its YAML, so with no credentials in `.env` the container's URL and
  `--dev` credentials replace whatever server the YAML names. To run against that server, put its
  URL, key and secret in `.env`.
- **`--headless` follows the same rules**: it needs Docker running, or a complete LiveKit in `.env`.
- A LiveKit `web-dev` did not start is never stopped. See `scripts/dev-livekit.sh`.

Media is reachable from the machine running `web-dev` only: the container advertises `127.0.0.1`,
so a browser on another machine (a LAN `VITE_URL`) reaches signalling but not media.

## Ports and cleanup

An unpinned daemon or Vite port is **this checkout's own**: derived from the checkout's absolute
path, it lands in 49152–65535 and is the same on every run here. The browser keeps its session
token and host-key pins per origin (`http://127.0.0.1:<VITE_PORT>`), so a restart keeps you signed
in. Different worktrees get different ports, so their runs do not collide. While the checkout's
port is held by something else, the run takes a random free port instead and says so on stderr;
that run's origin differs, so the browser starts without its saved session there. Both ports are
printed at startup.

A **pinned** port (`DAEMON_PORT`, `VITE_PORT`, a port in `VITE_URL` — pin one
when a real GitHub OAuth app needs a fixed redirect) that is already held is a startup error naming
the holder's pid and command. **`web-dev` never kills a process it did not start.**

What a run starts — the daemon and Vite (each in its own process group), its LiveKit container and
temp config — is stopped on every exit: normal, Ctrl+C, the terminal closing, or an error. It is
also written to **`tmp/web-dev.run`**, with each pid's start time: should a run die without cleaning
up (`kill -9`, a crashed terminal), the next run in the checkout stops exactly what that record
lists — never a pid since reused by another process — and refuses to start while the recorded run
is still alive. See `scripts/dev-process.sh`. Works on macOS's `/bin/bash` 3.2.

## Browser DEBUG mask

`dev.daemon.yaml` carries a top-level **`debug:`** key — a [`debug`](https://www.npmjs.com/package/debug)-package namespace mask served to the browser at **`GET /api/config`**. When set, the web app turns on scoped `[tddy]` console diagnostics. The default `dev.daemon.yaml` ships **`debug: "tddy:term:*"`**, which is aimed at debugging **terminal garbling / misalignment**.

| Namespace | What it logs |
|-----------|--------------|
| `tddy:term:write` | Bytes written **into** the terminal (length + hex/escaped preview) |
| `tddy:term:data` | Keystrokes / input sent **out** (`onData`) |
| `tddy:term:resize` | `cols`×`rows` resize events |
| `tddy:term:grpc` | gRPC terminal byte stream: recv length, ready/buffered state, hex preview, resize sequence |
| `tddy:term:session` | The one session terminal's feed, whatever carries it: recv length, ready/buffered state, hex preview |
| `tddy:term:life` | Terminal lifecycle (init, open, initial `cols`/`rows`) |
| `tddy:term:mouse` | Touch input routed to the TUI: taps re-synthesised as clicks, touch-scroll notches |
| `tddy:term:modes` | DEC private mode switches (`ESC[?…h/l`) in received output, and the mouse-tracking / alternate-screen state after the write — silent for chunks that switch nothing |
| `tddy:term:chrome` | The session terminal's connection chrome on each render |

**Precedence** (the daemon value is the baseline):

1. **`?debug=<mask>`** URL param — applies immediately for the session.
2. **`localStorage.debug`** — a per-browser override (e.g. DevTools: `localStorage.debug = 'tddy:term:write'`) persists across sessions.
3. **`debug:` from `/api/config`** — adopted on load, and **re-applied (invalidating any local override) only when the config value changes**.

Set `debug: ""` (or comment it out) in `dev.daemon.yaml` to disable. The legacy standalone **Debug logging** checkbox still force-enables `tddy:term:*` for that terminal.

## Automated checks

Static contract tests live in **`packages/tddy-e2e/scripts`** (`web_dev_contract` and `dev_script_contract` modules; `tests/web_dev_script.rs`, `tests/desktop_dev_script.rs`, `tests/dev_runtime_binaries.rs`). Run:

```bash
./test -p tddy-e2e-scripts --test web_dev_script --test desktop_dev_script --test dev_runtime_binaries
```

## Related

- [Web workspace setup](web-workspace-setup.md) — Bun / `tddy-web` package layout
- [Web terminal](web-terminal.md) — Browser terminal over RPC / LiveKit
- [Coder changelog](../coder/changelog/) — Release notes for the broader Coder area
