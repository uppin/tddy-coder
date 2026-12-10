# PRD: The per-user daemon socket handed over by the supervisor is served

**Date**: 2026-12-10
**Type**: Bug fix (daemon kernel)

## Summary

On a supervised host each mapped OS user's one daemon socket is created by root `tddy-supervisor` and handed to the daemon as a listener — but the daemon never serves it: adoption vets the socket by stat-ing its **path**, which sits inside that user's `0700` directory that the unprivileged daemon cannot traverse, so vetting fails and the descriptor is closed. Sessions of that user then have no daemon socket to reach.

## Acceptance criteria

- [ ] A handed-over listener that is genuinely that user's listening, owner-only socket is adopted and served even when the daemon cannot stat its path; a socket owned by another user, group/other-accessible, or not listening is still refused.
