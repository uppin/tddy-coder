# 2026-12-03 — Target key passphrase: the sessions pane listens while a resume is in flight

**Type:** Feature

A resume of a session on a target whose key the target's own agent lost blocks on the daemon's
passphrase question, and the sessions pane is the surface the operator is looking at.

`useSessionsDrawerPaneActions` tracks the resume in flight as `resuming:
{ sessionId, hostInstanceId } | null` — set from the session's owning host when `resume` starts,
cleared when it lands or fails. While it is set, `SessionsDrawerScreen` mounts the host application's
passphrase slot, `StartPassphrasePrompt` (`tddy-session-create-web`, through the
`StartPassphraseProvider` the app fills — session code never imports the dialog itself;
`src/sessionSeams.test.ts` pins that seam) with the session's host, `active` and the operator's
session token. Nothing listens when no resume is in flight, so a pane nobody resumes opens no stream.

The test double `aSessionServiceBackend` lets `resumeSession` answer later (a promise that settles
only when the spec says so), so a spec can hold a resume in flight.

Cypress: `cypress/component/ResumeAsksForTargetKeyPassphraseAcceptance.cy.tsx` — a resume in flight
shows the prompt for the session's host; no prompt is listened for once the resume lands.
