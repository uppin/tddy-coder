# 2026-12-04 — The drawer mounts the New-session modal and carries the More-options hand-off

**Type:** Feature

`SessionsDrawerDetailPane` mounts `NewSessionModal` **over** the session pane instead of rendering
a composer in its place; `SessionsDrawerScreen` holds the route the modal opened over (Close,
Escape and the backdrop return to it), the More-options hand-off it passes to the New-session form
through `SessionMainPane`'s one forwarded `createInitialValues` prop, and the notice a Shell start
shows when its tab did not open. `SessionMainPane.tsx` took exactly that one prop.

Product: [Session drawer § New session modal](../../../../docs/ft/web/session-drawer.md#new-session-modal).
