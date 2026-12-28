# 2026-12-28 — The shared Bazel cache has a size limit

- The shared disk cache grew to 60 GB in a few hours; it was collected by age only. `.bazelrc` now also
  limits it to 20 GB (`--experimental_disk_cache_gc_max_size`).
- `bazel-cache-gc.sh` applies the same limit where agents keep every Bazel server busy: when `ac`, `cas`
  and `tmp` take more than `TDDY_BAZEL_DISK_CACHE_MAX_SIZE_MB` (default 20480), it lowers the maximum age
  step by step and deletes what is older, never what the last 10 minutes used. Both the age pass and the
  size pass delete through one `delete_older_than` function now.
