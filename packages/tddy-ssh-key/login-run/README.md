# tddy-ssh-key login-run

The command line that runs a command by a target's login shell (`exec "${SHELL:-/bin/sh}" -lc …`),
with the POSIX shell quoting it needs. A **library**: stateless string shaping, no process, no
I/O, used by `tddy-ssh-key`'s loader and re-exported by `tddy-core` (which had owned the quoting).

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-ssh-key/login-run:tddy-ssh-key-login-run-unit
```
