# tddy-log-config

Flat-dependency class: `library`.

The log sink's YAML configuration values: `LogConfig` and the selectors, policies, outputs (`LogOutput`, with its fan-out normalisation) and rotation settings it names. A library of values so a config that names a `log:` section — the daemon's `daemon.yaml`, a tddy-coder config — needs no dependency on the sink that applies it.

`tddy-log` re-exports every name at its old path, and `tddy-core` re-exports `tddy-log`, so the readers of a `log:` section see no path change.
