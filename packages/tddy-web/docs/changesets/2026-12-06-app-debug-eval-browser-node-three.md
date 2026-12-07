# 2026-12-06 — n3 `eval-browser`: the eval approval spec mounts the client-web prompt

**Type:** Feature

`cypress/component/AppDebugEvalApproval.cy.tsx` — the six component tests for the eval approval
prompt (`#app-debug` n3): the full script, the session and the sign-in warning shown; Deny focused;
Run approves and Deny denies, once; 60 s without a decision denies; a framed mount shows nothing
and denies. The prompt itself lives in `tddy-client-web` (`appDebug/AppDebugEvalApproval.tsx`,
beside the eval runner) — `tddy-web` is the wiring package and holds no feature component — so the
spec mounts it through the `tddy-client-web/appDebug` barrel.
