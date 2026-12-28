# tddy-ssh-key

The one way tddy turns a locked SSH key into a usable one: check the key ssh would use, ask the
session's GitHub user once, load the key into its own ssh-agent with `ssh-add -t <lifetime>` — the
passphrase on the load's stdin only — and check again. One loader serves the daemon host (through
`tddy-spawn`'s `OsUserShell`, as the session's OS user) and any target (through its `RemoteShell`).
It never starts an ssh-agent and never stores a passphrase.

## Quick Start

### Development
```bash
scripts/bazel-run.sh build //packages/tddy-ssh-key:all
./test -p tddy-ssh-key --test settle_key
```

### Testing
```bash
./test -p tddy-ssh-key
```

## Architecture

The crate has three parts. `api/` (`tddy_ssh_key_api`) is the interface its callers depend on:
the key values (`KeyLifetime`, `PromptWait`, `PromptContext`,
`PassphraseRequest`/`OperatorPassphrase`, `KeyPrompting`, `SshDestination`, `KeyLoading`/`KeySite`,
`GitKey`, `KeyRefusal`), the new `KeySettler` port, and `MAX_PASSPHRASE_TRIES`. The
implementation (`src/`) depends on the api and re-exports it: the check and the load moved here
from `tddy-agent-launch` by the restructure engine and are generalised onto that surface
(`target_git_key.rs` is the probe, `key_settle.rs` the ssh-add load, `settle.rs` the settle
loop, `settle_key_for_ssh_host`/`settle_git_key` its entries). `login-run/`
(`tddy-ssh-key-login-run`, a library) holds `target_login_run` and the POSIX shell quoting it
needs. The loader is crate-leaf by design: `tddy-worktree-service` and the crates below
`tddy-host-service` must be able to name a prompt's answer, which is why `Passphrase` and
`AskpassOutcome` live here and `tddy-host-service` re-exports them.

## Documentation

### Product Requirements (What)
- [Cloning over SSH](../../docs/ft/daemon/clone-ssh-passphrase.md) - the daemon-host caller
- [A target session's git key](../../docs/ft/daemon/target-session-ssh-key.md) - the target caller

### Technical Implementation (How)
- [API surface](./src/lib.rs) - the declared modules and re-exports (the interface itself is `api/`, built as `tddy_ssh_key_api`)
- [Login-run library](./login-run/README.md) - the login-shell command line and its quoting
- [Changesets](./docs/changesets/) - Applied changeset history

## Related Packages
- [tddy-remote-shell](../tddy-remote-shell/README.md) — the `RemoteShell` port the loader runs over
- [tddy-spawn](../tddy-spawn/README.md) — `OsUserShell`, the daemon host as an OS user
- [tddy-host-service](../tddy-host-service/README.md) — the prompt asker behind `OperatorPassphrase`
