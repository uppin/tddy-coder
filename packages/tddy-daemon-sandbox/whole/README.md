# tddy-daemon-sandbox-whole

Flat-dependency class: `wiring`. This package holds `PlatformSandboxBackend`, the choice between the
platform sandbox backends (QEMU when `TDDY_SANDBOX_BACKEND=qemu`, else Seatbelt on macOS and
cgroups + namespaces on Linux), and `install_platform_sandbox_backend`, which a program calls once at
startup. `tddy-daemon-sandbox` itself names no backend: it spawns through the `SandboxBackend` port
of its `api/`.
