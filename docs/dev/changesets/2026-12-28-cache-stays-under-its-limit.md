# 2026-12-28 — The Actions cache stays under its 10 GB, and `master` keeps its entries

- A pull request's cache entries are deleted when it closes (`.github/workflows/closed-pull-request.yml`). Before, they
  stayed until another run cleaned up.
- When the entries that are left are above 8.5 GB together, the clean-up drops the oldest of pull requests and branches.
  It never drops one of `master`, and none of a run that is not finished
  ([ci.md § Superseded entries](../guides/ci.md#superseded-entries)).
- Cause: the cache reached 10.55 GB. `master` takes about 4.6 GB, and a pull request that rebuilds everything up to
  2.3 GB, so three of those did not fit.
