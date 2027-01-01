# 2027-01-01 — The token service is handed in

- `build_token_service_entry` takes the function that builds the gated mint; the crate builds the gate and
  passes it in.
- The protocol comes from `tddy-service-interface`; the dependency on `tddy-service` is gone.
