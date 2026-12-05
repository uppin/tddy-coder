# 2026-12-05 — A Coder workspace host advertises its lifecycle and starts or stops as a task with live output

The third node of the `#host-roster` streak ([#1122](https://github.com/uppin/tddy-coder/pull/1122)):
hosts gain an optional lifecycle, and its first provider is Coder.

- **tddy-host-service** — the `HostLifecycle` port and resolver (`HostLifecycles`,
  `NoLifecycle`), the Coder REST client (`CoderRestClient` over `reqwest`, approved
  2026-12-04), the `CoderHostLifecycle` provider (state over REST, start/stop as kept
  `host`-labelled `LoggedProcess` tasks), and the `GetHostLifecycle` / `StartHost` /
  `StopHost` handlers routed to the host's parent daemon. See
  `packages/tddy-host-service/docs/changesets/2026-12-05-host-roster-coder-lifecycle.md`.
- **tddy-service** — `host.proto`: lifecycle messages and the three RPCs; the generated
  `host_pb.ts` in `tddy-client-web` and `tddy-rust-typescript-tests` regenerated.
- **tddy-daemon** — wiring only: `wire_coder` mounts the lifecycle resolver and the
  session host's shared `TaskRegistry` into `HostServiceImpl`.

Decisions worth finding later: CLI for start/stop (its build log streams into the task for
free) and REST for state (the deadline/ttl the CLI does not print); schedule operations live
on the trait with an `Unsupported` default so every provider answers honestly until
`#host-roster` 7/10 serves them for Coder. The build-status words and workspace-detail shape
remain unverified against a real deployment
(`docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`, not claimed
by this change). The streak's successors consume this surface: n4 (roster), n6 (VM
provider), n7 (schedules), n8–n10.
