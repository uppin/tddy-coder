# 2027-01-02 — agent launch is given the start ledger and a main's tool names (#flat-t4 85a)

Row P34 of the flat-dependency allowlist is gone: `tddy-agent-launch` no longer names `tddy-tool-engine`, its
tests included. The start ledger's values and two ports (`SessionStartLedger`, `StartLedgers`) are in
`tddy-tool-engine/api`; `SessionTools` carries `StartLedgers` as its fourth port and `OfferedTools` answers the
tool names a project's main is pre-approved to call. The daemon behaves as before.

Only a host given no `SessionTools` behaves differently: it refuses to launch a project's main
(`this host has no exec tools installed, so it cannot launch a project's main`, `failed_precondition`) and to
begin, read or cancel a recorded start (`... so it cannot record a start`, as a tool error).

## Decisions

- The slice cuts P34. Node 85 was planned for P151, but no first slice of it cuts that row, and a PR that only
  moves types is not worth having. P151 stays for the later slices.
- The ledger is a fourth port in `SessionTools`, not a field of its own: a host that runs exec tools but cannot
  record the starts they ask for is not a state worth having.
- No fallback to an engine ledger, and no compatibility re-export of the moved values.
- Hand moves (operator, 2027-01-02): each moved value is an item that leaves a file that stays, which the
  restructure engine does not do.
- The daemon's project home and the launch read through one filesystem (`DaemonSessionHost::fs`), so
  `start_ledger_in` takes no `fs`.
- `tests/session_tools/fixture.rs` gives the lifecycle crate's own suites ports that list one tool and refuse the
  rest; the four wiring parts turn `real-tools` on and give their hosts the engine's.
