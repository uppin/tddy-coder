# tddy-service-whole-wiring-tests

Tests only. The `tddy-service` suites that run a presenter on a real `TddRecipe`: `TddyRemote` over gRPC, `TddyRemote`
over the `RpcBridge` path LiveKit uses, and the session view-adapter surface (`TddyRemote` and the ACP mirror). A deep
module's tests may not name another deep module's implementation; a wiring part may.
