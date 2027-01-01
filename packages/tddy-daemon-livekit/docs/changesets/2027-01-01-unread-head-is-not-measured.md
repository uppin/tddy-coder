# 2027-01-01 — A HEAD that git did not read is not "no commit"

**Type:** Bug Fix

When `git rev-parse HEAD` failed or ran out of time, a session room took the empty answer for a checkout without a
commit. It announced a commit to the empty sha and published the session's work as a commit without a parent. The syncer
resets its mirror to that parent, so it stopped for good.

`LocalCheckout` now measures `Measurement::HeadUnread` when git gives no `HEAD` but the checkout's own files name one.
Nothing is announced or published for that tick, and the next one tries again. A branch with no commit yet is measured
as before.

A room still opens while `HEAD` cannot be read. Its metadata then carries `summary_unavailable: true`, until the first
tick that reads `HEAD` writes the real summary.
