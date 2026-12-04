# 2026-12-04 — The primary-checkout claim

**Type:** Feature

`primary_checkout_claim.rs`: one live agent session at a time works in a registered project's
primary checkout (`main_repo_path`). `primary_checkout_holder(projects, live_sessions, listing,
path)` judges by canonical path over the recorded sessions' `repo_path`, reduced through the
`SessionListing` port; the refusal is FAILED_PRECONDITION naming the holding session's id and
display name. A `workspace` session neither takes the claim nor is refused by it; a stopped holder
holds nothing. Eight unit tests pin the rule.

Product: [Project concept § The primary-checkout claim](../../../../docs/ft/daemon/project-concept.md#the-primary-checkout-claim).
