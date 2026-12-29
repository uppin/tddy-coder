# tddy-tool-engine wiring tests

Tests of `tddy-tool-engine` that need **real** modules together — a **wiring node (tests only)**.
One suite here drives the task registry's own retention policy (the 200-task cap and its
eviction) through the real `execute_tool` executor; the registry lives behind the `Tasks` port,
so the crate's own tests run on the port's in-memory fake and cannot reach it.

Another (`work_item_link_access.rs`) links a session through `tddy-work-queue` and asks the tool engine who may
use the queue.
