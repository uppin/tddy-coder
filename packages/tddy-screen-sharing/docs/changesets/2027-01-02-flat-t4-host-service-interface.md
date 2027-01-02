# 2027-01-02 — Screen sharing names the host service's interface

**Type:** Refactor (#1719, `#flat-t4` 24b)

- The crate names `tddy-host-service/api` only (row P237 cut).
- The host-desktop suite moved to `whole/wiring-tests/tests/host_desktop_streams_acceptance.rs`, over the real store,
  keypair and prompt registry. One test stays inline.
- `ScreenSharingServiceImpl::running_bridge` says which process a bridge key runs as.
