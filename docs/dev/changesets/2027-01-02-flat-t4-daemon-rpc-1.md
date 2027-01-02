# 2027-01-02 — the daemon's RPC handlers off the app debug tools and discovery

**Type:** Refactor (#1713, `#flat-t4` 83)

- `tddy-daemon-rpc` is given the app debug tools as the `AppDebugTools` port of the new
  `tddy-app-debug/api`, with the values that cross it. Allowlist row P123 is cut.
- The `catalog.CatalogService` adapter (`CatalogHandler`, `CatalogServiceImpl`, `build_catalog_entry`,
  `CATALOG_SERVICE`) is `tddy-daemon-rpc`'s, and the other names it takes from `tddy-discovery` are read
  from `tddy-discovery/api`. Allowlist row P133 is cut.
- The moved names are not re-exported at their old paths: `tddy_app_debug::api::…`,
  `tddy_daemon_rpc::CatalogServiceImpl`.
- Five suites that need the real app debug tools or turn loops are in `tddy-daemon-rpc/whole/wiring-tests`.
  No test, refusal, audit record or answer changes.
