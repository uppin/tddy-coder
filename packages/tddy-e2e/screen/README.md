# tddy-e2e-screen

Flat-dependency class: `e2e_rig` (`testonly`), with no dependency on a crate of this repository. The client half of a
terminal: `ScreenParser` turns the bytes a program sends into the screen a person would see, and `input_encoding` turns
keys, mouse events and resizes into the bytes the program reads. `tddy-tui-testkit` re-exports both.
