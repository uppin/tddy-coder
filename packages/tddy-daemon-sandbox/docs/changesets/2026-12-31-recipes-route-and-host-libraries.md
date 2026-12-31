# 2026-12-31 — The route conversion and the loader lookup are here

**Type:** Refactor (#1663, `#flat-t4` n47c)

`runner_spawn` converts a `HarnessRoute` into the recipes' `JailRoute`. The `otool -L` lookup is the private
`host_binary_libraries` module. The edge to `tddy-sandbox-recipes` (P160) stands on the recipes being a library.
