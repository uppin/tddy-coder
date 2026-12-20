# 2026-12-20 — Caller locality: `HttpCaller`, `caller_locality`, `require_this_machine`

**Type:** Feature

`RequestMetadata` carries who sent an HTTP request (`HttpCaller { peer, forwarded }`, stamped by
the receiving host, never read from the body). New `locality.rs`: `caller_locality` is exhaustive
over `RequestTransport`, and `require_this_machine` refuses an elsewhere caller with
`permission_denied` naming the secret and where to type it. Documented in
[request-transport.md](../request-transport.md) (new Caller locality section).

Cross-package scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
