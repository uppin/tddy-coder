# 2026-12-06 — The common-room connector is a choice, and the warning tells the truth

**Type:** Feature

New `common_room_connector.rs`: the `CommonRoomConnectorFactory` port with `CommonRoomParts` (config,
RPC roster, peer-discovery handles, metrics, open rooms) and `LiveKitCommonRoomConnectors`, the
production answer — a one-line delegation to `DaemonCommonRoomConnector`, so deployed behaviour is
unchanged while a suite can substitute an in-memory room. In `common_room_supervisor.rs` only the
no-peer-discovery warning changed: it now names its real cause — the common room was configured after
this daemon started, so discovery was never assembled — instead of the misleading "assembled none at
startup".
