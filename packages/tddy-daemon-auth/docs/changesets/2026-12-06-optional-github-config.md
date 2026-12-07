# 2026-12-06 — Session identity split from GitHub sign-in

**Type:** Feature

New `session_identity.rs`: `build_session_identity` loads the daemon's signing key unconditionally —
`github:` block or not — and builds the `SessionTokens`, the session-user resolver and the
`auth.LiveKitTokenService` entry on it. `build_auth_entries_admitting` keeps only the GitHub parts
(`auth.AuthService`, the credential vaults): with no usable `github:` block it returns no entries but
still hands back the working resolver, and the dead `AuthBuildResult::unauthenticated()` shape is
gone (`build_auth_entries` loads its key unconditionally too). The `minter` parameter left the three
builders — the room-JWT mint belongs to the session identity.

New `mapped_login.rs`: the gate a caller acting for a user passes — token verifies **and** its login
is mapped in the daemon's `users.yaml`, read live, no default arm. Used by the settings service and
`token.TokenService` on every daemon.
