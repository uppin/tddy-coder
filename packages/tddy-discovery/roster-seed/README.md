# tddy-discovery-roster-seed

Flat-dependency class: `library`.

The roster seed codec: the session-agent roster a spawning daemon has already read travels to the
agent it spawns as the hex of its protobuf encoding in one environment variable
(`TDDY_SESSION_AGENT_ROSTER_SEED`), so the agent's first `tools/list` is right before any roster
stream has delivered a frame. The codec is generic over `prost::Message` — it encodes and decodes
any roster message and names no proto of its own, which is why it is a library and not part of
`tddy-discovery`'s `:api`: a library may not depend on an interface, and the roster messages live
in `tddy-service-interface`. `tddy-discovery` re-exports the seed's own wrappers at their old
paths.
