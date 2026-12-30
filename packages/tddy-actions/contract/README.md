# tddy-actions-contract

Flat-dependency class: `contract`.

The tool-host port of `tddy-actions`, without a resolution of its own: the `ToolHost` trait a tool's binary resolution is answered from (the environment, the `PATH`, the file questions, and where a build target's output is), and the `TargetBinary` value its target question names.

The resolution is the library `tddy-actions-tools`; the process adapter (`tddy_actions::tool::ProcessToolHost`) stays in `tddy-actions`. Tests declare their own host over the same port — `tddy-actions-testing` is the one shared fixture builder.
