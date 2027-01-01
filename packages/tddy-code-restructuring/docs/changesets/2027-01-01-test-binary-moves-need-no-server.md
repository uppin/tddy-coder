# 2027-01-01 — A test binary move does not wait for the language server

**Type:** Fix

- In a Bazel workspace, an operation that follows one which changed what is built has the server load
  the workspace's new description first. `move_test_binary_to_crate` asks the server nothing, so it no
  longer does. A plan of several test binary moves took a full load per move, about 12 minutes each in
  this repository, and hung when rust-analyzer froze in one.
- The new description stays due. The next operation that asks the server has it loaded, once, whatever
  the number of moves before it.
