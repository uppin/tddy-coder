# A crate move gives a caller that only tests the moved module a production dependency

**Status:** Open
**Recorded:** 2027-01-01

`move_module_to_crate` re-points every caller and adds the destination to its manifests. It adds it to
`[dependencies]` and to `deps` even when every path it re-pointed in that package is under `tests/`.

Seen moving `tddy_service::token_minting` into `tddy-service-interface`. The one caller in
`tddy-livekit-compat-tests` is `tests/token_service_livekit.rs`:

```rust
use tddy_service_interface::token_minting::TokenProvider;
```

and the engine wrote, in a crate that had no production dependency at all:

```toml
[dependencies]
tddy-service-interface = { path = "../tddy-service-interface" }
```

```python
    deps = [
        "//packages/tddy-service-interface",
    ],
```

It belongs in `[dev-dependencies]` and `dev_deps`. The build passes either way, so nothing flags it; it was
moved by hand. The engine should add the edge to the section that matches where the re-pointed paths are.
