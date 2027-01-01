# tddy-sandbox-contract

Contract — the sandbox's host-effect ports: the `PlanMaterializer`, `ExecReadProbe`,
`ContextDirBuilder` and `ContextTree` traits a wiring crate (`tddy-daemon`, `tddy-sandbox-app`)
injects the implementation of, the `SandboxPorts` handle that carries them, and the copy, symlink
and secret values they are asked about. The implementation is `tddy-sandbox`'s `SandboxEffects`;
the `:api` re-exports everything here.

It also holds the values a jail is planned with: `SandboxPlan` and its `SandboxBuilder`, the egress
policy and `SandboxError`. They assemble and validate their own types and do no I/O.
