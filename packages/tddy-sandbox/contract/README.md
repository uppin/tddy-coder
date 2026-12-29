# tddy-sandbox-contract

Contract — the sandbox's host-effect ports: the `PlanMaterializer`, `ExecReadProbe`,
`ContextDirBuilder` and `ContextTree` traits a wiring crate (`tddy-daemon`, `tddy-sandbox-app`)
injects the implementation of, the `SandboxPorts` handle that carries them, and the copy, symlink
and secret values they are asked about. The implementation is `tddy-sandbox`'s `SandboxEffects`;
the `:api` re-exports everything here.
