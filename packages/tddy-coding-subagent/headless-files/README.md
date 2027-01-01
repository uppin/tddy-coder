# tddy-coding-subagent-headless-files

The files a headless coding-agent conversation keeps under `<tddy_data_dir>/headless/<conversation>/`:
the owning daemon's tag, the record of files its plan wrote outside that directory, and their removal
at close and at a daemon's start-up sweep. Every disk reach goes through the `Fs` port.

A deep module (docs/dev/guides/flat-dependencies.md): it decides which conversations a daemon owns and
removes. Its users name the `HeadlessConversationFiles` port of `tddy-coding-subagent/api`, and
`tddy-daemon` installs `FsHeadlessConversationFiles`.
