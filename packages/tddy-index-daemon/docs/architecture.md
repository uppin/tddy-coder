# tddy-index-daemon architecture

`tddy-index-daemon` is the warm code-index service; see
[code-index-service.md](code-index-service.md) for how the one
implementation is served over its transports.

## Dependencies the library does not have

The library names no stdio implementation. Its `whole` binary serves the
service over this process's stdin/stdout itself
(`whole/src/serve.rs`, `tddy_stdio::StdioEndpoint::from_process_stdio`),
and the binary keeps its own `tddy-stdio` dependency for that. The
library's former `tddy-stdio` dependency was unused and was dropped in
`#flat-t4` 12 (PR #1571, row `P478`): a deep crate depends only on what
its own code names, and a transport the binary chooses stays the binary's
dependency.
