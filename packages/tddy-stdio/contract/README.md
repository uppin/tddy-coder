# tddy-stdio-contract

Flat-dependency class: `contract`. The `StdioFraming` port: host a service on a duplex byte channel and get a client for the peer.

A crate that speaks RPC over a socket or a pipe pair takes a `Framing` from its caller instead of building a
`tddy_stdio::StdioEndpoint`. The wiring side passes `tddy_stdio::framing()`; tests pass `tddy_stdio_testing::framing()`.

`FramingSlot` is what a crate keeps in a `static` when its code is reached through free functions and so takes the
framing from its binary: one install per slot, with `NoStdioFraming` before it and `StdioFramingAlreadyInstalled`
after it.
