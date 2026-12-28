# 2026-10-18 — `tddy-livekit-rpc-web`'s `startEchoServer` task intermittently exceeds its 60 s timeout

**Deferred (consent):** 2026-10-22 — user: "defer the remaining", given during `#satellite` 16/16, the sweep ([#695](https://github.com/uppin/tddy-coder/pull/695)). Not taken by the stack; stays open.
**Category:** Flaky test (CI), cause not yet found
**Source:** CI of [#645](https://github.com/uppin/tddy-coder/pull/645), then the investigation draft
[#651](https://github.com/uppin/tddy-coder/pull/651)

The `Web tests` job goes red with two failures and a lower test count:

```text
"before all" hook for "handles server streaming":
  `cy.task('startEchoServer')` timed out after waiting `60000ms`.
"before all" hook for "discovers EchoService via ServerReflectionInfo bidi stream":
  `cy.task('startEchoServerWithReflection')` timed out after waiting `60000ms`.
```

`reflection.cy.tsx` and `transport.cy.tsx` each fail in their `before all` hook, which skips their other eight tests
(2,859 tests run instead of 2,867). Each spec spends its full 60 s first, so the job also runs two minutes long.

## What is known

- **Not tied to one change.** Seen on `master` at `b73c97e0`, on `feature/satellite/coder-participant`, and on one
  attempt of #645. The same job passed on `master` at `ceec3dd2`, on #645's first run, and on all four attempts of the
  #651 hunt. Of the runs looked at, about one in three failed.
- **Not the image.** The failing runs on `master` and #645 pulled the same `livekit/livekit-server:master` digest as the
  passing ones (`sha256:5fa6c11e…`). This also is not the pull: a step already pulls it before the specs, and the pull
  finishes minutes earlier in the log.
- **Not reproducible locally.** `LivekitDockerTestkit.start()` completed in 240–380 ms, six of six.
- **A healthy start in CI is under a second**: `docker run` returned in 354–909 ms, the port mapped in about 25 ms,
  probe 1 failed fast (`fetch failed`, the container not yet listening), probe 2 answered 200, and the echo server
  printed `READY` about 0.2 s later.
- **The failure is a bare task timeout**, not one of the testkit's own errors (15 s for the port mapping, 20 s for
  readiness, 10 s for the echo server's `READY`). So the plugin process stalled rather than the container being slow.
  Two constructs in the testkit can do that; see
  [the testkit entry](2026-10-18-livekit-docker-testkit-can-stall-the-event-loop-with-no-deadline.md).

## The specs as Bazel tests

The specs run as Bazel tests (`scripts/bazel-web-rust.sh`) against one server that runs before the test starts, so the
`cy.task` makes no docker call: no image pull, no `docker run`, no port lookup. The readiness probe has a deadline.

20 runs, 2 at a time, on a shared 16-core host (load about 25 to 30), all passed; 40 task starts:

| Part of `startEchoServer` | min | median | max |
|---|---|---|---|
| readiness probe of the running server | 0 ms | 7 ms | 24 ms |
| server token | 0 ms | 3 ms | 30 ms |
| spawn to `READY` | 54 ms | 72 ms | 160 ms |
| the whole task | 54 ms | 80 ms | 207 ms |

A run takes 61 to 70 s. The server's own start (`scripts/livekit-ci-server.sh`) is outside every task.

## What is open

**The cause is not proven.** The failure did not happen here, and no failing sample exists with the testkit's phases.
What the task holds is bounded: the probe, and the 10 s wait for `READY`, each fail by name. So a bare task timeout
would mean the plugin process or the Cypress task channel stalled, which the docker calls explain and nothing else
measured does. The docker calls remain in a developer's run without `LIVEKIT_TESTKIT_WS_URL`
([the testkit entry](2026-10-18-livekit-docker-testkit-can-stall-the-event-loop-with-no-deadline.md)).

## What would close it

The check `Web tests with Rust programs` running without this timeout on CI's runners over time, or a failing sample:
`--test_env=DEBUG=tddy:livekit-web:*` on the Bazel test prints a timestamped line per phase.
