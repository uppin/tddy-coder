# tddy-github-session-token

Flat-dependency class: `library`.

The session token's format and its stateless crypto: the `v2` token a minting daemon signs with its
own Ed25519 key and any daemon that can resolve that key verifies — the signer, the verifier, the
claims, the key id, the token kinds and principals, and the lifetimes. No I/O and no key
distribution: the format takes a `SigningKey` and hands back verification questions, because the
crate that owns and publishes key material (`tddy-daemon-auth`) sits above it.

It is a library rather than part of `tddy-github`'s `:api` because a library may not depend on an
interface, and the ten crates that only mint, read or renew a token need none of the GitHub
surface. `tddy-github` re-exports it at its old paths.
