# 2027-01-01 — A LiveKit container's host ports stay its own until it is gone

**Type:** Bug Fix

**Problem.** Suites that start their own LiveKit container failed now and then with Docker's "failed to bind host port …
address already in use". The testkit asked the operating system for a free port, released it, and handed the number to Docker, which bound
it seconds later. In between, the operating system could give the same port to any other program that asked for a free one. A file
of recently used ports kept two testkits apart for most of the time, but not a testkit and another program.

**Fix.** `HostPorts::reserve()` claims a block of ports below the range that the host hands out by itself, and holds the claim with a
listener until Docker has removed the container. Blocks that are claimed or have a port in use are skipped. When no block is left, or the
host's range cannot be read, the start fails and says why. The file of recently used ports is gone.

**Measured** on one host, old and new testkit starting real containers at the same time while another program kept opening ports:
29 of 69 starts failed with the old one (27 on a TCP port, 2 on a UDP port), 0 of 65 with the new one.
