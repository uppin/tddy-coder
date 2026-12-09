# tddy-askpass

`ssh-add`'s askpass helper for a key the daemon loads as an OS user — a stdin relay.

When the key loader (`tddy-ssh-key`) loads a locked key into an agent, it runs
`ssh-add -t <lifetime> <key>` with `SSH_ASKPASS` pointed at this program. ssh-add runs it with its
question as the only argument and reads the answer from stdout. The loader has already written the
passphrase to the load's stdin — that is the only place it travels — so the helper prints the one
line it reads from its own stdin, and relays ssh-add's question to stderr, where the loader reads why
a load failed. It asks nobody and opens no connection.

## Behaviour

- The line read from stdin (with a newline appended when the input ended without one) goes to stdout,
  exit 0. The loader writes the passphrase and exactly one newline.
- The question — never a secret — goes to stderr.
- Stdin that cannot be read, or stdout that cannot be written: exit 1, stderr states the cause.

## Who runs it

Not a human: the key loader sets `SSH_ASKPASS` to this binary (resolved beside the daemon executable,
then on `PATH`) in the environment of the `ssh-add` it runs, on the daemon host; on a target the
loader writes the same one-line contract as a shell helper into the login's `~/.ssh`. It ships with
`./install`, `./release` and `./publish.sh` next to `tddy-remote-git-repo`.

Behaviour: [cloning over SSH](../../docs/ft/daemon/clone-ssh-passphrase.md). The daemon's end:
[`tddy-host-service/docs/clone-askpass.md`](../tddy-host-service/docs/clone-askpass.md).
The loader: [`tddy-ssh-key/`](../tddy-ssh-key/).
