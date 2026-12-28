# tddy-changeset-format

**Class: library** — the changeset record values and their file codecs: the `changeset.yaml`
manifest and its work queue, the work-queue records and their on-disk store, `.session.yaml`'s
record, the agent-activity records, the tab roster, the pending question and the participant
metadata block, and the unified session directory's path layout. Every disk reach goes through
the filesystem port (`tddy-fs`); the crate holds no domain decision of its own.
