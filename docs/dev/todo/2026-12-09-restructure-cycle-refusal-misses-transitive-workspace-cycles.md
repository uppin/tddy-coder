# 2026-12-09 — a cross-crate move carries a dependency line that closes a transitive cycle, and no check refuses it

**Category:** Tool defect (`tddy-tools restructure`)
**Source:** the `#key-unlock` agent-key-loader restructure (PR #1187, 2026-12-09)

`move_module_to_crate` surveys the moved file's paths and carries a manifest dependency line for
every crate the code names — resolved through **the origin's re-exports only**. When the moved code
names an item through a *sibling* workspace crate's re-export of the destination
(`use tddy_host_service::askpass::Passphrase;` where `tddy-host-service` re-exports
`tddy-ssh-key`'s `Passphrase`), the survey leaves the path at the re-exporting crate and writes
`tddy-host-service = { path = … }` into the destination's `[dependencies]` — closing the cycle
`tddy-ssh-key → tddy-host-service → tddy-ssh-key`.

Neither `restructure check --deep` nor `apply`'s pre-flight refused it: the cycle refusal guards
destination→**origin** edges, not transitive workspace cycles. The cycle surfaced only as cargo's
`cyclic package dependency` at the apply's compile gate, with the edits left on disk.

Remedies: an engine op that rewrites a cross-crate `use` to the defining crate (the survey already
computes `defined_at`), or a cycle check over the whole workspace graph at plan time.

- **Claimed by:** none
