# 2027-01-01 — `restructure` moves code that names an interface crate

A cross-crate move in a Bazel workspace carries the interface crates (`tddy_x_api`, declared only in
`BUILD.bazel`) its code names into the destination's build file, instead of refusing them as
undeclared. This holds for modules, clusters and test binaries, and for names that appear only in
function bodies.
