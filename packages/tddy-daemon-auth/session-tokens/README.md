# tddy-daemon-auth-session-tokens

Flat-dependency class: `library`.

What a daemon signs and verifies session tokens with: `SessionTokens` (its own signer and a verifier
over every daemon's tokens), `DirectorySessionTokenVerifier`, the `KeyDirectory` port it resolves a
peer's key through, `StandaloneKeyDirectory`, and the renewal of an agent's token. No I/O and no state
between calls: the one lookup is a port the wiring fills.

The signing key on disk (`DaemonSigningKey`), GitHub sign-in and the credential vaults are
`tddy-daemon-auth`'s. The token format is `tddy-github-session-token`'s.

## Test

```bash
scripts/bazel-run.sh test //packages/tddy-daemon-auth/session-tokens:all
```
