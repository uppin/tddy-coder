# 2026-12-28 — A cancelled run has no required checks

- A push and a `ready_for_review` at the same moment start two Bazel runs of one commit, and one cancels the other. The
  cancelled one reported `Rust build`, `Rust tests` and `Rust lint` as failed, and a merge was refused although the other
  run had passed them.
- These three jobs now take another name, such as `Rust tests (cancelled run)`, when a job they need was cancelled. The
  other run alone decides.
- A commit whose only run was cancelled still cannot merge: its required checks are missing.
- An unbuilt draft has none either. It lists the three skipped jobs by the expression of their name.
