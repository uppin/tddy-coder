# 2026-12-31 — Session tokens move to a library part

**Type:** Refactor

`signing_key` keeps the key on disk. `SessionTokens`, the verifier, the `KeyDirectory` port and the
agent-token renewal are in `session-tokens/` (`#flat-t4` 33, PR #1628). `SessionTokens::new` takes a
signer, `DirectorySessionTokenVerifier::new` takes a public key, and `login_resolver` is a method of
`SessionTokens`.
