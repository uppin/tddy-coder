# 2027-01-02 — A long stderr line no longer hides why a server ended

**Type:** Fix

The account of how a server ended quotes at most 500 bytes of each stderr line and says how many it left
out. rust-analyzer had logged its settings, a 10.6 MB line, and the account quoted all of it. The refusal of
a settings command that failed quotes its stderr the same way.

Reference: [server-exit.md](../server-exit.md#what-the-account-says).
