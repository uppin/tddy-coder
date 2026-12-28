# tddy-sandbox-runner-whole

Flat-dependency class: `wiring`. This package builds the `tddy-sandbox-runner` binary: it constructs
`tddy_fs::DiskFs` — the real-disk adapter the program entry points own — and hands it to
`tddy_sandbox_runner`, whose library takes the filesystem port from its caller and touches no
disk of its own.
