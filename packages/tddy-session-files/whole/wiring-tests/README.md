# tddy-session-files-whole-wiring-tests

Wiring tests (tests only) of `tddy-session-files` that exercise the real context walk — the
manifest, the reach and the reads through `tddy-sandbox`'s `SandboxEffects`, the implementation of
the context-tree port. A deep module's own tests may not depend on that implementation, and the
test fixture deliberately answers no context walk, so the suites that assert the walk's answers
live here, with every assertion unchanged.
