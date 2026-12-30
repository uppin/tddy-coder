# 2026-12-30 — Running a program as another OS user behind an interface

**Type:** Refactor

`GithubCli`, the tooling probe and the host file reader take `Arc<dyn UserProcesses>` in their
constructors; `HostServiceImpl::new` gives them a refusing one until the daemon replaces them.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-as-user-process-port.md).
