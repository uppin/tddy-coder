# tddy-e2e-coder

Flat-dependency class: `e2e_rig` (`testonly`). Starts the `tddy-coder` program with the stub agent and drives it over gRPC
and stdio. The program is a runfile, so a change in it rebuilds the program and reruns these suites, and relinks none.

- `a_coder()` describes a program to start; `.start()` returns a `CoderProcess`, which stops it when dropped.
- `RemoteStream` is one `tddy.v1.TddyRemote/Stream` call, over either transport.
- `stdio` is this rig's own client of the framed RPC protocol that `tddy-coder --stdio` serves.
