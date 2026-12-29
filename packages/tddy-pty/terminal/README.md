# tddy-pty-terminal

A **library** (part of `tddy-pty`): `strip_resize`, the codec of the in-band OSC resize sequence, and
`terminal_writer`, which duplicates a PTY master's descriptor so that dropping the writer types
nothing into the terminal. It spawns nothing and keeps no state.
