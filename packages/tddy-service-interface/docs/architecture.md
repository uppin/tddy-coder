# tddy-service-interface — architecture

**Class: `interface`** (`tools/flat-dependencies/crates.json`). This crate is the protocol of
`tddy-service` pulled out into a crate of its own: everything a caller needs to speak the wire
without linking any implementation.

## What lives here

- **The generated protobuf / connect-rpc / tonic code.** `build.rs` (moved here with `build/`)
  compiles the `.proto` files of this crate with tonic-build and prost-build through
  `tddy-codegen`, exactly as `tddy-service`'s build script did; `exec_tool_tonic_adapter_supplement.rs`
  is appended to its output. The root module layout (`proto`, `gen`, `tonic_*`) is kept identical to
  `tddy-service`'s old layout so the generated `crate::…` paths and the build scripts of
  `tddy-index-daemon` and `tddy-terminal-rpc` (which emit adapters naming these modules) hold.
- **`SERVICE_DESCRIPTOR_BYTES`** — the combined serialized `FileDescriptorSet` the gRPC
  `ServerReflection` service serves at runtime.
- **`tonic_status`** — `to_tonic_status` / `to_rpc_status`, the one conversion pair every tonic
  adapter converts a refusal through. `tddy-codegen`'s `TONIC_STATUS_PATH` names this crate, so the
  adapters it emits reach the pair as `tddy_service_interface::…`; `extern crate self as
  tddy_service_interface` keeps the path nameable from inside the crate itself.
- **Wire constants and coordinates** — `service_coordinates`, `session_activity`,
  `session_agents`, `worktree_activity`, `participant_identity`: the values two ends of a broadcast
  must agree on.
- **The redacted `Debug` impls** (`auth_redacted_debug`, `operator_prompts_redacted_debug`) of the
  generated credential-carrying types, so a credential can never reach a log through a derived
  `Debug`.
- **The Codex OAuth scan / validation helpers** (`codex_oauth_scan`, `codex_oauth_validate`) and
  `CodexOAuthDetected::from_authorize_url`.
- **The pure frame builders** — `convert_acp` (ACP protobuf-mirror builders), `acp_replay`
  (`session_update_frame`, `agent_text_frame`) and `convert`
  (`session_document_approval_to_server_message`): written purely on generated types, so a caller
  can stamp and wrap frames without linking the implementation.
- **`TokenProvider` / `SessionTokenAuthenticator`** and `json_to_proto_value` (in `convert.rs` /
  `tonic_status.rs`).

## What does not live here

The service implementations (`EchoServiceImpl`, the terminal / observer / presenter-intent
services, `TokenServiceImpl`), the transcript file I/O, and every conversion that reaches
`tddy-core` (`PresenterEvent`, `ClarificationQuestion`, `UserIntent`) stayed in `tddy-service`.

## Dependency shape

It depends on libraries, contracts and other interfaces only (`tddy-rpc`) — never on an
implementation — so any crate that needs nothing but the protocol depends on this one instead of
`tddy-service`. `tddy-service` depends on this crate and re-exports it (`pub use
tddy_service_interface::…`), so every existing `tddy_service::proto::…` path keeps resolving.

## The `.proto` files as data

Two filegroups serve the schema texts to other targets: `protos` (public; `unbundle_service_split`
in `tddy-service` and the schema-pinning tests read the files through it — a `deep → interface`
edge the flat-dependency rule permits) and the exported `proto/tddy/v1/remote.proto`
(`tddy-session-worktree`'s `branch_worktree_intent_acceptance` compiles the contract in).

## Testing

The crate's own suites run with the scoped Bazel gate:

```bash
scripts/bazel-run.sh test --disk_cache= //packages/tddy-service-interface:tddy-service-interface-unit //packages/tddy-service-interface:test-service_coordinates
```

The four acceptance tests moved here unchanged from `tddy-service` (`linking_mints_no_session`,
`screen_sharing_carries_no_passphrase`, `service_coordinates`, `session_proto_reserved_fields`);
they changed only their Bazel home, not their assertions.
