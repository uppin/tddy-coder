# tddy-stdio-testing

Flat-dependency class: `library_for_tests`. `framing()` implements the `StdioFraming` port of `tddy-stdio-contract`
over the frame codec and the engines of `tddy-rpc`, so the tests of a crate that takes the port need no edge to
`tddy-stdio`. `packages/tddy-stdio/tests/test_framing_interop.rs` holds the two to the same wire.
