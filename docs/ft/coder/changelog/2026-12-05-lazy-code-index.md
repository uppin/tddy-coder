# 2026-12-05 — Language servers start on first use

A session start loads no code index. The index loads on first use: the Code pane, a navigation request, an
agent code tool, or `tddy-tools restructure`. It starts only the code's own language server
(rust-analyzer for a Rust workspace, never for a tree that is not Rust), and the index daemon lets a server
go after ten minutes unused. `./run-index-daemon` warms only with `--warm`. See
[Warm code-intelligence daemon](../warm-code-intelligence-daemon.md).
