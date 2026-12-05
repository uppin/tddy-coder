# 2026-12-05 — livekit 0.12.2

The daemon's LiveKit SDK moves from 0.7.47 to 0.12.2 (PR
[#1151](https://github.com/uppin/tddy-coder/pull/1151), `#bounds` 2/14). A failed or cancelled
join now closes its signalling and session upstream (livekit/rust-sdks #1745); room-close
participant/track leaks from 0.11/0.12 are included. No behaviour change in tddy's own code.
Local builds need `LK_CUSTOM_WEBRTC` repointed to libwebrtc tag `webrtc-a545de4`.
