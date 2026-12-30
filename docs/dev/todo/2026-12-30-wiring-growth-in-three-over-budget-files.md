# 2026-12-30 — Wiring lines added to three files already over the 500-line budget

`#flat-t4` 59 (PR #1602) added port wiring or import lines to files already over budget:
`tddy-daemon/src/runtime/mount_host.rs` (621 to 625 production lines),
`tddy-session-lifecycle/src/connection_service/svc_activity_ports.rs` (513 to 518) and
`tddy-telegram-control/src/telegram_bot.rs` (809 to 811). A move-only split of each is its own change.
