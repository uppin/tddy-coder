# 2026-12-03 — Target key passphrase: the endpoint asks an operator directly

**Type:** Feature

`AskpassEndpoint::ask_operator(operator, subject) -> AskpassOutcome` raises an `SshKeyPassphrase`
prompt only `operator` (a GitHub user) is shown, with `subject` shown as it is — no clone grant, no
ssh prompt text, no helper — waits within the prompt's lifetime and the endpoint's answer window, and
returns the decrypted answer (`Core::prompt_for_answer`, made reachable). The caller is
`tddy-agent-launch`'s target-key passphrase flow (`#target-key` 3/3), which asks on the operator's
behalf itself rather than through an ssh child's helper.

`Passphrase::from_plaintext(plaintext)` is public, so a caller outside the module — and a test double
of an operator — can hold a passphrase with the same zero-on-drop and redacted guarantees as one the
endpoint decrypted.

Tests: `asking_an_operator_raises_their_passphrase_prompt_and_returns_the_decrypted_answer` and
`an_operators_prompt_nobody_answers_expires` in `tests/askpass_prompt_rpc.rs`.
