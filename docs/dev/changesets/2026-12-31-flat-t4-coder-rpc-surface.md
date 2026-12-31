# 2026-12-31 — A coder run is handed its RPC surfaces

**Type:** Refactor

PR #1631 (`#flat-t4` 54b) takes `tddy-coder` off the implementations of `tddy-service` and
`tddy-github`, without a behaviour change. The rows `P79` and `P80` leave the allowlist.

- `tddy_coder::rpc_surfaces::RpcSurfaces` builds what a run serves, one method per transport;
  `tddy_coder_cli::ServiceSurfaces` implements it and `wire_engines` puts it in `RunEngines`.
  `SessionParticipantOptions` takes it too.
- `SessionParticipantHost::token_provider` became `open_token_service`: the host hands over the finished
  `token.TokenService`, so provider and identity gate are joined by the wiring.
- The GitHub sign-in of `--web-port` is a value, `WebSignIn`.
- `tddy-coder` takes the generated protocol from `tddy-service-interface`.

Durable reference: [the participant host](../../../packages/tddy-coder/docs/participant-host.md).
