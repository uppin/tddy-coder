# tddy-build-whole

Flat-dependency class: `wiring_tests_only`. The build plugins' `example_*` acceptance tests, which execute real builds: they drive the real `tddy-build` engine (graph, executor, action cache) with each plugin registered, over the fixtures under `examples/`. A deep module may not depend on another deep module's implementation even in tests, so these live in a wiring part of their own — alongside the engine and all five plugins.
