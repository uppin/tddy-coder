//! The endpoint of the whole `#unbundle` effort, expressed as tests rather than claimed in a
//! changeset.
//!
//! The brief was *"move most of the code from tddy-daemon and tddy-tools and leave them only for
//! high-level wiring"*. Nodes 1–8 moved 73 of 90 RPC methods and left ≈21,500 lines, of which 3,699
//! was wiring — and left `DaemonSessionHost` intact, because family C is precisely what needed
//! its 60 fields and its `self_arc` handle. Node 9 is what makes the brief true, and these are the
//! assertions that stop it being true only in prose.

use std::path::{Path, PathBuf};

fn daemon_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// `connection_service.rs` and its 59-file directory are deleted, not thinned.
#[test]
fn the_connection_service_module_is_gone() {
    assert!(
        !daemon_src().join("connection_service.rs").exists(),
        "connection_service.rs still exists"
    );
    assert!(
        !daemon_src().join("connection_service").exists(),
        "the connection_service/ directory still exists"
    );
}

/// `self_arc` exists only because `DaemonSessionHost` exists: a `&self` handler had to produce an
/// `Arc<Self>` for `tddy_sandbox_runner::HostRpcHandler`. With that bridge in `tddy-daemon-sandbox`,
/// nothing needs it.
///
/// This is also the end of the pre-existing failure every changeset in this stack forwarded —
/// `self_arc called before set_self_handle`. It is not fixed; its subject is deleted.
#[test]
fn the_self_handle_that_only_the_god_object_needed_is_gone() {
    let mut files = Vec::new();
    rs_files(&daemon_src(), &mut files);

    let mut hits = Vec::new();
    for f in &files {
        if let Ok(text) = std::fs::read_to_string(f) {
            if text.contains("self_arc") || text.contains("set_self_handle") {
                hits.push(f.display().to_string());
            }
        }
    }

    assert!(
        hits.is_empty(),
        "self_arc / set_self_handle survive in {hits:?}; the pre-existing \
         'self_arc called before set_self_handle' failure ends by deleting its subject, not by \
         fixing the test"
    );
}

/// Every module left in the daemon is wiring, configuration, or its own settings service.
///
/// A whitelist rather than a line count, because "under 6,000 lines" would still pass if a session
/// module stayed and something else left.
///
/// Paths relative to `src/`, not bare file names. A bare-name whitelist that had to admit
/// `index_daemon/registry.rs` would have admitted *any* `registry.rs` anywhere under `src/` —
/// including a session module reintroduced under that name, which is the one thing this test
/// exists to catch. Qualifying the four `index_daemon/` submodules by their directory keeps the
/// set exact.
#[test]
fn every_module_left_in_the_daemon_is_one_of_the_endpoint_set() {
    const ENDPOINT: &[&str] = &[
        "main.rs",
        "lib.rs",
        "server.rs",
        "startup.rs",
        "runtime.rs",
        "config.rs",
        "daemon_settings.rs",
        "daemon_config_service.rs",
        "local_socket_server.rs",
        // `#bounds` 13/13's counting layer over the local socket's tonic server: no RPC method,
        // no session state, mounted only by `local_socket_server::serve_connection_uds` — it
        // records the calls the socket answers on the daemon's registry and answers nothing
        // itself.
        "metrics_grpc.rs",
        "user_sessions_path.rs",
        "tddy_user_config.rs",
        "relay_idle.rs",
        // Lifecycle of the `tddy-index-daemon` child this endpoint spawns: lazy get-or-spawn,
        // readiness, restart on death, idle stop, cancellation on shutdown. Wiring by this test's
        // criterion — it implements no RPC method, holds no session state, touches no
        // `SessionHost`, and its only caller is `runtime.rs`, which builds it from the
        // `index_daemon:` config section, ticks its idle reaper and shuts it down. It is the
        // startup/shutdown code `runtime.rs` would otherwise carry inline, for one child process.
        "index_daemon.rs",
        "index_daemon_body.rs",
        "index_daemon/error.rs",
        "index_daemon/registry.rs",
        "index_daemon/spawn.rs",
        // `IndexDaemonRegistry` as the `IndexChannel` a session's index-backed `Lsp*` executor
        // dials: a four-line delegation to `connect`. Wiring by the same criterion — no RPC
        // method, no session state, no `SessionHost`, and its only caller is `runtime.rs`, which
        // hands the registry to `select_lsp_executor`. It can live nowhere else: the port is
        // `tddy-lsp-executor`'s, which this crate depends on, and the registry is this crate's.
        "index_daemon/lsp_channel.rs",
        // The adapter that makes the common room `tddy-daemon-auth`'s `KeyDirectory`: it reads
        // the signing keys peers advertise out of `tddy-daemon-livekit`'s registry. Wiring by the
        // same criterion — no RPC method, no session state, built only by `runtime.rs` — and it
        // can live nowhere else: the key directory is auth's port, and the LiveKit crate is barred
        // from reaching auth by its own `dependency_boundary_unit`, so only the crate that
        // depends on both can join them.
        "common_room_key_directory.rs",
        // `#keyring` 6/9's sync engine, assembled over this daemon's own signing key, LiveKit
        // transport and key directory. Wiring by the same criterion as
        // `common_room_key_directory.rs` just above — no RPC method, no session state, built only
        // by `runtime.rs` — and it can live nowhere else: `tddy-credential-sync` and
        // `tddy-daemon-livekit` may not depend on each other, so only the crate that depends on
        // both can join them.
        "credential_sync.rs",
        // `#keyring` 8/9's account-linking adapters: `tddy-accounts`' `AccountLinker` and
        // `LinkedAccountStore` ports, implemented over `tddy-github`'s device flow and
        // `tddy-daemon-auth`'s session vaults. Wiring by the same criterion — no RPC method, no
        // session state (an attempt is a pending approval, not a session), built only by
        // `runtime.rs` — and it can live nowhere else: `tddy-accounts` depends on neither
        // `tddy-github` nor `tddy-daemon-auth`, so only the crate that depends on all three can
        // join them.
        "account_linking.rs",
        // `#provider-route` 1/9's `ProviderModelProbe` adapter: `tddy-accounts`' port implemented
        // over the daemon's `reqwest` client. Wiring by the same criterion as
        // `account_linking.rs` — no RPC method, no session state, built only by
        // `account_linking::accounts_service_over` — and it lives here because `tddy-accounts`
        // deliberately carries no network stack, so only the crate that holds the HTTP client can
        // implement the port.
        "provider_model_probe.rs",
        // The Coder deployment probe: `tddy-accounts`' `CoderDeploymentProbe` port implemented
        // over the daemon's `reqwest` client. Wiring by the same criterion as
        // `provider_model_probe.rs` — no RPC method, no session state, built only by
        // `account_linking::accounts_service_over` — and it lives here because `tddy-accounts`
        // deliberately carries no network stack, so only the crate that holds the HTTP client can
        // implement the port.
        "coder_deployment_probe.rs",
        // The daemon's `CoderCredentialSource`: `tddy-host-service`'s port answered from the
        // vault through `tddy-accounts`' `CoderAccounts`, converting between the two crates'
        // credential forms. Wiring by the same criterion — no RPC method, no session state,
        // built only by `runtime/mount_host.rs` (`wire_coder`) — and it lives here because only
        // the crate that holds the accounts vault can read a Coder account's credentials from it.
        "coder_credential_source.rs",
        // The daemon's `CoderWorkspaceSource`: asks a Coder deployment for a token's workspaces
        // over the daemon's `reqwest` client. Wiring by the same criterion as
        // `coder_deployment_probe.rs` — no RPC method, no session state, built only by
        // `wire_coder` — and it lives here for the same reason the probe does: the HTTP client
        // is the daemon's, made over HTTP so a host without the `coder` CLI still lists.
        "coder_workspace_source.rs",
        // `#provider-route` 2/9's `RouteSupport` adapter: `tddy-accounts`' port answered by the
        // harness route matrix in `tddy-agent-backend`. Wiring by the same criterion — no RPC
        // method, no session state, built only by `account_linking::accounts_service_over` — and
        // it lives here because `tddy-accounts` deliberately does not depend on the harness crates.
        "provider_route_support.rs",
        // The LiveKit plugin installed behind the session host's room ports: called by
        // `runtime.rs` and by the suites that stand a host up the way the daemon does, so the two
        // cannot wire the plugin differently.
        "livekit_host_ports.rs",
        // `#host-roster` 4/10's roster wiring: `tddy-host-roster`'s ports (host directory,
        // lifecycle resolver, remote shells, daemon disk) implemented over the daemon's
        // registry, vaults, target shells and common room. Wiring by the same criterion —
        // no RPC method, no session state, built only by `runtime/mount_host.rs`
        // (`wire_host_roster`) — and it lives here because only the crate that holds those
        // handles can join them.
        "host_roster_wiring.rs",
        // `host_roster_wiring`'s port adapters (disk source, clock, derived hosts, shells),
        // split out of `host_roster_wiring.rs` to keep that file under its size record. Wiring by
        // the same criterion — no RPC method, no session state, called only by
        // `host_roster_wiring::wire_host_roster`.
        "host_roster_wiring/adapters.rs",
        // `runtime.rs` as a directory (`#satellite` 16/16): its pieces, each wiring by the same
        // criterion as `runtime.rs` itself — no RPC method, no session state, built and called
        // only by `runtime::build` and the host that starts the `RuntimeTasks` it hands back.
        // `env`/`tasks`/`telegram_wiring` are the topics the file's first cut took out of it;
        // `identity`, `integrations`, `build_context` and the five `mount*` files are `build`
        // decomposed into the stages it runs.
        "runtime/build_context.rs",
        "runtime/env.rs",
        "runtime/identity.rs",
        "runtime/integrations.rs",
        "runtime/mount.rs",
        // The 2026-12-07 bounds-sweep split of `runtime/mount.rs`: the workspace-root and runner
        // helpers that served `BuildContext` moved here. Wiring by the same criterion as the
        // `mount*` files — no RPC method, no session state, called only by `runtime::mount`.
        "runtime/mount/workspace_roots.rs",
        // `mount_host`'s app-debug sibling: builds the one `AppDebug` instance, attaches it and
        // registers its service entry — wiring by the same criterion as the `mount*` files
        // (`#app-debug` n1).
        "runtime/mount_app_debug.rs",
        // The demo VM service this daemon builds and gives its session host: wiring by the same
        // criterion as the `mount*` files, no RPC method of its own, built once by
        // `runtime::mount_host`.
        "runtime/mount_demo_vm.rs",
        "runtime/mount_accounts.rs",
        "runtime/mount_entries.rs",
        "runtime/mount_host.rs",
        // `mount_host`'s shared-open and watch-store helper, split out of `mount_host.rs` to keep
        // that file under its size record. Wiring by the same criterion as the `mount*` files —
        // no RPC method, no session state, called only by `runtime::mount_host`.
        "runtime/mount_host/open_shared.rs",
        // `#key-unlock` 5/7's askpass endpoint and daemon git key gate, built once at mount and
        // handed to the session host, the worktree service and the queue fetch. Wiring by the
        // same criterion as the `mount*` files — no RPC method, no session state, called only by
        // `runtime::mount_host`.
        "runtime/mount_host/git_key_gate.rs",
        // The daemon's settling `GitKeyGate` (`#flat-api` 8/9), moved here from `tddy-daemon-rpc`:
        // it runs the key loader as the operation's OS user through `tddy-spawn`, which
        // `tddy-worktree-service` (the port's owner) must stay below. Wiring by the same criterion
        // as `git_key_gate.rs` — no RPC method, no session state, built once by
        // `runtime::mount_host`.
        "runtime/mount_host/settling_git_key_gate.rs",
        // `mount_host`'s as-user host readers — the host tooling probe and the user-file reader —
        // split out of `mount_host.rs` to keep that file under its size record. Wiring by the same
        // criterion as the `mount*` files — no RPC method, no session state, called only by
        // `runtime::mount_host`.
        "runtime/mount_host/host_readers.rs",
        // `#queue-truth` 5/12's Coder-target item-state monitors: the bus subscriber and the
        // reconciler it runs, built from the daemon's follower registry and the queue's routing
        // door. Wiring by the same criterion as `host_readers.rs` — no RPC method, no session
        // state, called only through `runtime::queue_sync`.
        "runtime/queue_sync/target_state.rs",
        // `#queue-truth` 6/12's readiness holds: the roster-fed facts and the refresh run on a
        // session's lifecycle, a roster update or a limits edit. Wiring by the same criterion as
        // `target_state.rs` — no RPC method, no session state, called only through
        // `runtime::queue_sync`.
        "runtime/queue_sync/holds.rs",
        // `#queue-truth` 10/12's item worktrees: the facts read off the disk and git, the listener
        // the worktree service announces its removes, cleans and restores to, and the sweep at
        // start. Wiring by the same criterion as `holds.rs` — no RPC method, no session state,
        // called only through `runtime::queue_sync`.
        "runtime/queue_sync/worktrees.rs",
        // `#queue-truth` 12/12's trunk: the refresh run on a trunk commit or the tip's checks
        // settling, over the host's inbox. Wiring by the same criterion as `holds.rs` — no RPC
        // method, no session state, called only through `runtime::queue_sync`.
        "runtime/queue_sync/trunk.rs",
        "runtime/mount_socket.rs",
        // `#queue-truth` 4/12's composition of the queue's item state: the per-OS-user routing door,
        // its outbox and delivery loop, and the applier of what a peer sends. Wiring by the same
        // criterion as the `mount*` files — no RPC method of its own, built once by
        // `runtime::mount_host` and attached by `runtime::mount`.
        "runtime/queue_sync.rs",
        // `#queue-truth` 7/12's composition of the queue's PR sync: one `QueuePrSync` per OS user
        // over the host's GitHub inbox, one inbox subscription per repository with an assigned PR,
        // each announcement handed to the sync as it arrives. Wiring by the same criterion as
        // `queue_sync.rs` — no RPC method of its own, built and attached once by `runtime::mount`.
        "runtime/queue_pr.rs",
        "runtime/queue_pr/tests.rs",
        "runtime/last_run_sweep.rs",
        "runtime/tasks.rs",
        // `#flat-t4` 15's daemon adapters for `tddy-telegram-control`'s session ports
        // (catalog, presenter, registry and identity): thin delegations to the modules that
        // own each operation. Wiring by the same criterion as `telegram_wiring.rs` — no RPC
        // method, no session state, built only by `telegram_wiring::build_telegram` — and
        // they live here because only the crate that depends on both the control plane's
        // ports and the session modules can join them.
        "runtime/telegram_ports.rs",
        "runtime/telegram_wiring.rs",
        // `#flat-t4` 41's GitHub clients, identity probe and trunk-watch inbox: thin adapters
        // over `tddy-github` and `tddy-github-inbox`, handed to the crates that use them through
        // their ports. Wiring by the same criterion as `telegram_ports.rs` — no RPC method, no
        // session state, built only by the composition root.
        "runtime/github_ports.rs",
    ];

    let mut files = Vec::new();
    rs_files(&daemon_src(), &mut files);

    let mut unexpected: Vec<String> = files
        .iter()
        .map(|f| {
            f.strip_prefix(daemon_src())
                .unwrap_or(f)
                .display()
                .to_string()
        })
        .filter(|p| !ENDPOINT.contains(&p.as_str()))
        .collect();
    unexpected.sort();

    assert!(
        unexpected.is_empty(),
        "these are still in tddy-daemon but are not wiring: {unexpected:?}"
    );
}
