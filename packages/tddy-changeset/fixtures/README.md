# tddy-changeset-fixtures

**Class: library for tests** — the sessions layout a PR stack lives in, for the tests of the
crates that read or write one: a host's data directory, session directories with their
`.session.yaml` and `changeset.yaml`, and the work queue a session owns, every write through the
filesystem port (`tddy-fs`) over `tddy-changeset-format`'s records.
