# 2026-12-05 — livekit 0.12.2

**Type:** Architecture Change · PR [#1151](https://github.com/uppin/tddy-coder/pull/1151) (`#bounds` 2/14)

`livekit "0.7" → "0.12"` (resolved 0.12.2, webrtc-sys 0.3.55). `livekit-api` stays `"0.5"`
(0.5.2) and the direct `livekit-protocol` pin stays `"0.7"`: the only direct protocol use is
`room_roster.rs`, which names the server-API participant type. No source change was needed.
`pin_webrtc_runtime()` (#899) stays.
