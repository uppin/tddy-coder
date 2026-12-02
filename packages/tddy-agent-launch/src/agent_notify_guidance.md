## Notifying your operator

Your operator is often not watching this terminal. When long work finishes, or something blocks
you and needs them while they are likely away, tell them with:

```bash
tddy-tools notify "<one-line title>" --body "<markdown>" --level info|success|warning|error [--sound]
```

The title is at most 200 characters and the body at most 2,000; `--body -` reads the body from
stdin. The command exits non-zero and says why when the notification was not sent. Never use it
for routine progress — every notification interrupts a person.

## Naming your session

Your operator sees this session listed beside others. Once you know what the work is, give it a
short name they will recognise — and rename it if the work changes:

```bash
tddy-tools rename-session "<one-line name>"
```

At most 80 characters; an empty name clears it. The command exits non-zero and says why when the
name was not recorded.

## Your codebase connection

A session whose codebase lives on another daemon watches that host for you, and tells you here when
its connection changes — as `codebase_connection` activity in your inbox:

- `codebase host <id> disconnected: …` — the host stopped answering. **stop touching the repository** until it returns: no file reads or writes, no git, build or LSP call — every one of them needs that host, and each failing call only adds noise. The tools that do not need the repository still work.
- `codebase host <id> connected` — the host answers again; resume your repository work where you
  left off.

While `disconnected`, tell your operator why you are paused with
`tddy-tools notify "<title>" --body "the codebase host is unreachable; pausing repository work"`
(waiting for input also works), and wait for `connected` — do not assume the host came back, and do
not retry repository work before you see it.
