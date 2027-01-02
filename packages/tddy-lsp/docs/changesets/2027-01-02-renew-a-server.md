# 2027-01-02 — A server whose root changed is replaced, not told again

**Type:** Fix

`LspClient::renew` makes the root's settings again and, when they differ, stops the server, waits until it
has ended, and starts another with them. It takes the place of `describe_root_again`, which gave a running
server its new settings with `workspace/didChangeConfiguration`: rust-analyzer kept what it had analysed of
every earlier description, so its memory grew with each operation of a long run.
`RootSettingsSource::section` is gone with it.

`rust_analyzer_environment()` starts every rust-analyzer with `MALLOC_ARENA_MAX=2`. Only glibc reads it, so
it is a no-op on macOS.

References: [workspace-root.md](../workspace-root.md#settings-that-depend-on-the-root),
[server-exit.md](../server-exit.md#rust-analyzers-settings).
