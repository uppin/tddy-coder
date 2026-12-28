# 2026-12-27 — The crate reads GitHub's provider from the interface

**Type:** Refactor

- `telegram_github_link.rs`'s GitHub `use` paths moved from `tddy_github` to
  `tddy_github_api::api` (the provider trait and device-login types) and to
  `tddy_github_session_token` (the session token), the two new targets of `tddy-github`; its BUILD
  deps and Cargo manifest name them instead of `tddy-github`.
- `complete_telegram_link_via_stub_exchange` now takes `&impl GitHubOAuthProvider` rather than the
  concrete stub, whose unit test drives a scripted provider of its own with the same assertions;
  the daemon's stub provider stays covered by `tddy-telegram-control`'s kept test edge (`T41`).
- Row `P350` (`tddy-telegram → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the suite kept its assertions and stayed green.

Node n7 of `#flat-api` (#1462).
