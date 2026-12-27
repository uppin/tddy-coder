# 2026-12-27 — A full repaint draws the whole screen where the process has no terminal
**Type:** Bug Fix

`VirtualTui` renders through `HeadlessBackend`, which knows the client's size and cursor position itself.
`CrosstermBackend` asked the process's own terminal for both. Without one, `Terminal::clear` and `Terminal::resize`
failed before they reset the buffer the next frame is compared with, so a requested snapshot came out blank and a
resize left out every cell that had not changed. The failure was logged at debug level only; it is a warning now.
`tests/virtual_tui_full_repaint.rs` pins it.
