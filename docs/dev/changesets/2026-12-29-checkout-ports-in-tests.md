# 2026-12-29 — The tests of a checkout's ports do not depend on who holds a port

**Type:** Fix

- `dev_checkout_own_port` (`scripts/dev-process.sh`) says which port a checkout has of its own, whether or not
  something holds it. `dev_checkout_port` starts from it, as before.
- Three tests in `tddy-e2e/scripts` took the port of a first run for the checkout's own. When another process already
  had that port, the first run had moved to a random one, and the test failed. They now ask for the own port and hold
  exactly that one.
