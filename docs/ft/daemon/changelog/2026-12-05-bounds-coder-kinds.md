# 2026-12-05 — A stopped Coder workspace is named as stopped

An RPC call that could not reach its target names why: `RemoteShellError::Unreachable` carries
an `UnreachableKind` (`WorkspaceStopped`, `AuthExpired`, `VersionMismatch`, `Transport`)
classified from what the `coder` CLI printed, and a transcript follower, hook-log follower or
detach watcher that sees one of the three terminal kinds waits its long cap between probes and
says why once, instead of retrying every half second. Parked followers are counted on the
`coder.parked_followers` limit.
