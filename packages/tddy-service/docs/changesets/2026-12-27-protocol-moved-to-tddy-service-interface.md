# 2026-12-27 — The protocol moved to tddy-service-interface

**Type:** Refactor

`#flat-api` 1/9. The generated protocol this crate used to compile — the protobuf / connect-rpc /
tonic code, the combined `SERVICE_DESCRIPTOR_BYTES`, `tonic_status`, the wire constants, the
redacted `Debug` impls and the pure frame builders — is now
[tddy-service-interface](../../tddy-service-interface/docs/architecture.md), a crate of class
`interface`. This crate's build script, `build/` and `buf.*` moved there; the root module layout
(`proto`, `gen`, `tonic_*`) is re-exported (`pub use tddy_service_interface::…`), so every
`tddy_service::proto::…` path keeps resolving.

What stayed here: the service implementations (`EchoServiceImpl`, the terminal / observer /
presenter-intent services, `TokenServiceImpl`), the transcript file I/O, and every conversion that
reaches `tddy-core` types. The 33 callers that needed only the protocol now depend on the
interface crate directly.
