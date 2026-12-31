# 2026-12-29 — A test that checks nothing does not pass

**Type:** CI

- `host_offers` (`tddy-sandbox-fixtures`) is what a jail test asks. Where `TDDY_HOST_OFFERS` names the capability, a
  host that cannot create a jail fails the test; elsewhere the test prints `SKIP:`.
- The job with host tools and `scripts/bazel-acceptance.sh --capabilities` name what they offer in that variable. The
  job writes the log of every test into its own log (`--test_output=all`).
- `scripts/bazel-skips.sh` reads a `SKIP:` line that libtest wrote after `test <name> ... `.
- The six tests that need root, and seven that need `bun`, `cargo`, a built daemon or `claude`, are `#[ignore]`d and
  assert what they need. None of them returns early and passes.
- `docker_images_build_and_cache` (was `..._when_daemon_available`) fails where the docker daemon is not reachable.
