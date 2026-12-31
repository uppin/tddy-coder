# The flat-dependencies guard judges an `:api`'s unit test as the interface

`tools/flat-dependencies/graph.py` counted `//packages/<crate>/api:api-unit`, the in-crate unit tests that
`tddy_rust_api` declares, as part of `<crate>`. The guard therefore read an edge from the crate to its own
interface out of a test of the interface itself. A deep module may depend on an interface, so nothing showed; a
library may not, so a library could not have an `:api` at all (`#flat-t4` 44 found it, `tddy-projects`).

`:api-unit` of a package whose path ends in `/api` now joins the node `<crate>:api`. Its other dependencies are
judged by the rules of an interface, which permit no more than a deep module's. A crate's own unit tests are
attributed as before. No allowlist row or class changes.
