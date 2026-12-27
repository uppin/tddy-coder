# tddy-e2e-install-config

Flat-dependency class: `wiring_tests_only` (`testonly`). `install_supervisor.rs` runs `./install` into a scratch tree and
checks what it leaves with `tddy-supervisor`'s own configuration parser and `tddy-daemon-kernel`'s stop budget. It needs
those two crates, so it is an integration test and not an e2e rig.
