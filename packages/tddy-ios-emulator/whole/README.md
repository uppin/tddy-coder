# tddy-ios-emulator-whole

Flat-dependency class: `wiring`. This package builds the `tddy-ios-emulator` binary by wiring
`tddy-ios-emulator`'s `IosSimulatorClient` into `tddy-screenshare`'s bridge loop (`run_bridge` and
`run_inspect`), keeping the `tddy-ios-emulator` library itself free of the full `tddy-screenshare`
implementation under Bazel.

Its integration test (`tests/bridge_binary.rs`) verifies the binary's start report contract over
stdin/stdout.
