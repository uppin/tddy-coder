# A language server that goes away (tddy-lsp)

A server that cannot answer any more fails what is waiting on it, and says how it ended.

## What a caller sees

- A request in flight when the server ends, and every later request on that client, is refused with
  `LspError::ServerExited(how)`.
- `LspClient::how_it_ended()` answers the same account, or `None` while the server runs. A caller that
  waits on a server without sending it anything reads this.
- Every notification stream of the client ends. The account is already there when a subscriber sees
  its stream end.

## What the account says

`how` is the exit status and the end of what the server wrote to stderr: its last 20 lines, and the
first panic's message when the backtrace has pushed it out of them (`stderr_tail.rs`). Of a line longer
than 500 bytes it has the start, and says how much it left out: rust-analyzer logs whole protocol
messages, and one of those can be megabytes. A server stopped by its host says so.

## When a server counts as gone

`server_body.rs` watches the process for as long as the task runs:

- the process exits, on its own or killed;
- it closes its stdout. It then has 5 s to exit (`EXIT_AFTER_OUTPUT`), after which it is stopped;
- its host cancels the task.

What an exited server wrote is waited for up to 1 s (`OUTPUT_DRAIN`), longer only mattering when a
process it started still holds the pipe.

The registry gives the next caller a new server.

## The fake server

`tests/server_exit_test.rs` drives these with `tests/bin/fake_lsp.rs`.

## rust-analyzer's settings

`rust_analyzer_settings()` is what every rust-analyzer the workspace starts is given as
`initializationOptions`: cache priming off. rust-analyzer 1.94.1 frees memory when priming ends, which
can leave a query refused with `ContentModified` until the next edit.
`LspAllowList::rust_only` sends it, and `tddy-code-restructuring` starts from it.

`rust_analyzer_environment()` is the environment each is started with: `MALLOC_ARENA_MAX=2`. glibc gives a
process up to eight memory pools per core, and memory freed in one is not reused by another. With two,
rust-analyzer 1.94.1 held 14 to 22% less after the same work on generated workspaces of 24 to 48 crates, in
the same time. Only glibc reads the variable, so on macOS it does nothing.
