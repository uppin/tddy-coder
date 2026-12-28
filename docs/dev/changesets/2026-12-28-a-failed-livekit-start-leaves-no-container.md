# 2026-12-28 — A failed LiveKit start leaves no container

**Type:** Bug Fix (test infrastructure)

**Problem.** `LiveKitTestkit::start_on` (tddy-livekit-testkit) built the `ContainerAsync` value only
after `image.start()` returned, so a start that failed — for example on a host port another program
already holds — left the container Docker had created behind in the "created" state. Nothing ever
removed it: the value whose Drop would have, was never built. The next run listing containers named
after the same ports then found a leftover it could not attribute.

**Fix.** On a failed start, `start_on` removes the container by the name it gave it (force, with its
volumes) and then returns the original error unchanged. A container Docker never knew is nothing to
remove — its 404 answers as success. A removal that fails for another reason is added as context to
the original error, so neither is lost.

**Decisions.** Remove in the failure path rather than build the value early: the value is typed on a
running container, and only the failed start knows the name to remove. Not logged-and-ignored — a
removal that fails for a real reason would otherwise strand a container again, the very bug fixed.
