# tddy-actions-testing

Flat-dependency class: `library_for_tests`.

The one fixture builder of the tool-host port: `a_tool_host` / `AToolHost`, the host a test hands a launcher so that nothing of the developer's own `PATH`, `$HOME` or `TDDY_*_BINARY` variables reaches tool resolution. Its file questions go through the `Fs` port the test names, the way the daemon's own host reads them.

It depends on the contracts of the two ports it binds — `tddy-actions-contract` and `tddy-fs-contract` — and on no implementation.
