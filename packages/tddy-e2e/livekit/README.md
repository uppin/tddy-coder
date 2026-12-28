# tddy-e2e-livekit

Flat-dependency class: `e2e_rig` (`testonly`). Puts the `tddy-coder` program in a LiveKit room and drives it from another
participant, as the web client does. It links the `tddy-e2e-coder` rig, the wire types and the LiveKit SDK, and not
`tddy-livekit`, which is part of the program.

- `a_room()` is a room of its own on the server `LIVEKIT_TESTKIT_WS_URL` names. `.seat(identity)` is what a program needs to
  join it (`CoderLaunch::in_room`), `.join(identity)` joins it from the test.
- `Guest::terminal_of(&mut coder)` is the `Terminal` of the `tddy-e2e-coder` rig, over the room's data channel. It waits until
  the program is in the room, and fails with the program's stderr when the program ends first.
- A message of the program larger than one packet arrives in parts, which the rig joins itself (`src/chunks.rs`). The rig
  sends keys and sizes only, so it splits nothing.

Run: `scripts/bazel-livekit.sh //packages/tddy-e2e/livekit:all`.
