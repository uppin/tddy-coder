# 2027-01-02 — The caller's hosts as a port

**Type:** Refactor (#1739, `#flat-t4` 24e)

- `api::caller_hosts::CallerHosts` lists a caller's SSH-config and derived hosts and resolves a derived host.
  `HostServiceImpl` implements it.
- `ResolvedDerivedHost` and `DerivedHostResolutionError` are in `api::caller_hosts`; the crate root no longer
  re-exports them.
