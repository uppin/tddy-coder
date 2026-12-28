# tddy-session-split-whole-wiring-tests

Wiring tests (tests only) of `tddy-session-split` that build the split context dir over the real
context walk — `tddy-sandbox`'s `SandboxEffects`, the implementation of the context-tree port. A
deep module's own tests may not depend on that implementation, and the test fixture answers no
context walk, so the suites that assert the walk's preamble live here, with every assertion
unchanged.
