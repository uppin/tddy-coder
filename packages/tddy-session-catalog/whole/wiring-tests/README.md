# tddy-session-catalog-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-session-catalog` that need a second deep
module, so `tddy-session-catalog` itself carries no edge to it:

- `session_catalog_acceptance.rs` and `session_catalog_red.rs` write action manifests to disk and populate a
  catalog from them through `tddy-session-store`'s `FsActionSummaryLister`.
