# 2027-01-01 — `restructure` creates a crate's interface

A module or cluster move with `"to": "packages/x/api"` and `"name": "<package>-api"` creates the interface
and wires it into its crate: the build file, the crate root and `mod.rs`, `has_api`, the re-export, and the
package list the flat-dependency guard reads.
