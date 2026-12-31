# tddy-coding-agent-specs-files

Flat-dependency class: `library`.

The coding-agent spec files, embedded: every `specs/*.yaml` tool file as an `include_str!` constant, the base agent-env set beside it, and the exec tool-name lists a Claude launch pairs with them, and the terminal key-name table (`terminal_keys`). Text and values only — it does no I/O and depends on nothing.

`tddy-coding-agent-specs` re-exports everything here; a test of another crate that reads the spec files or the tool names takes them from this crate, which is all it needs of the spec machinery.
