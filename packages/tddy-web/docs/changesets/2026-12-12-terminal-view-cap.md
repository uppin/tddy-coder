# 2026-12-12 — The view-cap story's e2e spec

**Type:** Feature

`cypress/e2e/terminal-view-cap-stories.cy.ts` — the scoped Storybook e2e over the view-cap story
(`components/Terminal View Cap`): t1 prints, four other terminals are shown in turn (t1's view
evicted), t1 is shown again and holds everything it printed while it had no view, with exactly four
terminals rendered.
