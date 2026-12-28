# tddy-sandbox-darwin-whole-wiring-tests

Wiring tests (tests only) of `tddy-sandbox-darwin` that need the sandbox's real host effects —
the materialiser that fills a jail's copies and the exec-read probe that lowers a binary's reads —
which a deep module's own tests may not depend on. The suite is macOS seatbelt, nonhermetic.
