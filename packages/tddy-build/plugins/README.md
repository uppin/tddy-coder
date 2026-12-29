# tddy-build-plugins

Flat-dependency class: `wiring`. Assembles the build-plugin registry (buildroot, docker, qemu, cargo and bun recipes) that the programs hand to the build server, the `build` dispatch and the VM image build. `tddy-build` knows no target types; this part chooses them.
