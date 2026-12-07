# 2026-12-06 — A hub-backed common-room connector for runtime suites

**Type:** Feature

New `connector.rs`: `HubCommonRoomConnectors`, what a suite hands
`RuntimeOptions::with_common_room_connector` so a daemon built by the real `runtime::build` joins an
in-memory `RoomHub` the way the LiveKit connector joins a real one — its discovery participant under
the bare instance id publishing its advertisement, its RPC participant under `daemon-{instance}`
serving the roster, and the registry its key directory reads kept synced with the room (synced
*before* the daemon advertises, so a peer that sees this daemon can count on being known back). Teardown
on disconnect.
