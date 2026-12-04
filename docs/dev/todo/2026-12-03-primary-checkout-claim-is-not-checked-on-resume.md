# 2026-12-03 — The primary-checkout claim is checked at start, not at resume

**Category:** Future enhancement
**Source:** docs/dev/1-WIP/2026-12-03-new-session-modal.md (n34)

The claim refuses a start whose agent would work in a project's primary checkout while another live
agent session does. A stopped holder does not hold it, by design. Resuming that stopped session
after another session took the checkout starts a second writer, and nothing refuses it.

**Why deferred:** resume has its own admission path (`resume_session_at_session_coordinate`,
already over its complexity budget), and n34 covers starts.

**What closing it takes:** call `primary_checkout_holder` from the resume path for a session whose
recorded `repo_path` is the primary checkout, with the same refusal. Add an acceptance test in
`primary_checkout_claim_acceptance.rs`.
