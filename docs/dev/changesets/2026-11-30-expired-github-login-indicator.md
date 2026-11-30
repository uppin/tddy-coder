# 2026-11-30 — Expired GitHub sign-in indicator (n18)

**Type:** Fix · **PRD:** [docs/ft/web/expired-github-login-indicator.md](../../ft/web/expired-github-login-indicator.md),
[docs/ft/daemon/session-auth.md](../../ft/daemon/session-auth.md) · **Phase:** shipped green (all 7 steps implemented; red tests pass, plus new 401-recording and polling tests)

## Why nothing surfaced (State A)

| # | Gap | Where |
|---|-----|-------|
| G1 | A GitHub 401 becomes a plain `WorkflowError` string (`GitHub API … returned HTTP 401: …`); nothing classifies or records it. | `packages/tddy-github/src/github_rest_common.rs:104`, `:222` |
| G2 | The work-queue / PR tools resolve the vault token and pass GitHub's error straight back to the agent; no one is told the token is dead. | `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/github.rs:44-56` (`GithubSource::client`), callers in `ops.rs` |
| G3 | `GetAuthStatus` reports only `vault_state`; there is no field for "GitHub rejects your token". | `packages/tddy-github/src/auth_service.rs:252-272`, `packages/tddy-service/proto/auth.proto` `GetAuthStatusResponse` |
| G4 | The web reads auth status once on mount (`establishSession`) and never again. | `packages/tddy-web/src/app/auth/useAuth.ts:203-246` |
| G5 | The profile icon has no attention state at all. | `packages/tddy-workspace-web/src/signin/UserAvatar.tsx` |
| G6 | `SessionIdentityRefusal::NoVaultsConfigured` ("no credential vault is available to this session start…") is returned both when the daemon has **no vaults** and when it has vaults but the session holds **no token** (`vault_key` empty) — the latter is the resumed-session case and needs "sign in again". | `packages/tddy-agent-launch/src/session_acting_identity.rs:343-349` (`vault_store`) |

## Decisions

- **D1 — Where the state lives.** `SessionVaults` keeps, in memory, per login (subject), the last
  GitHub answer that rejected that login's token: `record_github_rejection(subject, problem)` /
  `github_rejection(subject) -> Option<String>`. `SessionVaults::retain` (what every real sign-in
  calls) **clears** it. Not persisted: a restart forgets it; the next failing call records it again.
  Rationale: the vault already is "the operator's GitHub credential" for every consumer (auth
  service, session access, work-queue tools), so no new shared object needs wiring.
- **D2 — Wire.** `GetAuthStatusResponse` gains `GitHubCredentialState github_credential_state = 4`
  (`UNSPECIFIED` / `OK` / `REJECTED`) and `string github_credential_problem = 5`. Authenticated →
  `OK` or `REJECTED` + problem; unauthenticated → `UNSPECIFIED`, `""`. prost names the values
  `GithubCredentialStateOk` / `GithubCredentialStateRejected` (the enum name's `GitHub` does not
  strip the `GITHUB_` prefix); TS: `GitHubCredentialState.GITHUB_CREDENTIAL_STATE_REJECTED`.
- **D3 — Recording.** `tddy_github::github_rest_common::is_rejected_credential(&str)` recognises
  `returned HTTP 401`. `SessionAccountAccess::report_github_rejection(problem)` records against the
  vault owner (`subject_of(vault_key)`). Recording sites: wherever a GitHub call made with a token
  from `SessionAccountAccess::acting_token` fails (green step 4).
- **D4 — Fail fast after a rejection.** `SessionAccountAccess::acting_token` refuses with
  `SessionIdentityRefusal::GithubRejected(problem)` while a rejection is recorded for the owner —
  message names the 401 and "sign in again in Tddy". (`acting_identity`/commit paths unchanged.)
- **D5 — Resumed sessions.** `vault_store()` returns `NoSignIn` when vaults are wired but
  `vault_key` is empty; `NoVaultsConfigured` stays for "no vaults wired". Both map to a status in
  `status_of_refusal` (`NoSignIn`/`GithubRejected` → `unauthenticated`). `default_provider_account`
  must treat `NoSignIn` like `NoVaultsConfigured` (→ `Ok(None)`), as today.
- **D6 — UI learns by polling**, not a stream: `GetAuthStatus` every 60 s while authenticated, plus
  on `window` `focus`. Cheap (no GitHub call) and needs no new streaming RPC.
- **D7 — UI.** Auth port gains `githubCredentialProblem: string` (empty = fine). `UserAvatar`
  reads it from `useAuth()`: red "!" badge, trigger `aria-label` "Open profile menu — sign in
  again", tooltip `role="alert"` with *Sign in again* (calls `onLogout`) and × dismiss; dismissal is
  component state keyed by the problem text (a new text re-shows it; reload re-shows it); the menu
  shows the problem above *Sign out*.

**Open for the operator (continuing with the recommendation):** should *Sign in again* go straight
to `login()` instead of sign-out → sign-in? Recommended: sign out (D7) — it is the path the
operator used successfully, and the device-flow desktop has no one-click re-auth.

## Failing tests (red)

| Test | Package | Fails because |
|------|---------|---------------|
| `tests/github_rejection_acceptance.rs` (3; 1 guard passes) | tddy-credentials | `record_github_rejection` / `github_rejection` are stubs |
| `tests/github_credential_rejection_status_acceptance.rs` (3) | tddy-github | `GetAuthStatus` returns `UNSPECIFIED` |
| `github_rest_common::rejected_credential_unit_tests::a_401_is_a_rejected_credential` | tddy-github | `is_rejected_credential` stub returns false |
| `session_acting_identity_tests::{a_session_with_vaults_but_no_sign_in_is_told_to_sign_in_again, a_reported_github_rejection_is_recorded_against_the_vault_owner, a_token_github_rejected_is_refused_naming_the_401_and_sign_in_again}` | tddy-agent-launch | `NoSignIn` not produced; `report_github_rejection` stub; no `GithubRejected` refusal |
| `cypress/component/UserAvatarSignInAgainAcceptance.cy.tsx` (4; 1 guard passes) | tddy-workspace-web | `UserAvatar` renders no badge/tooltip |

Story: `packages/tddy-storybook/src/tddy-workspace-web/UserAvatar.stories.tsx` (`SignedIn`, `SignInAgain`).

## Green — what the executor implements, in order

1. **tddy-credentials** `src/sessions.rs`: add `rejections: Mutex<HashMap<String, String>>` to
   `SessionVaults` (init in `new`); implement `record_github_rejection` (insert) and
   `github_rejection` (clone). In `retain`, remove `subject` from `rejections` on both the open and
   pending paths (before returning `Ok`). Gate: `./test -p tddy-credentials`.
2. **tddy-github** `github_rest_common.rs`: `is_rejected_credential` = `error.contains("returned HTTP 401")`.
   `auth_service.rs::get_auth_status`: replace `..Default::default()` with
   `github_credential_state` / `github_credential_problem` from `self.vaults().and_then(|v| v.github_rejection(&claims.login))`
   (`Some(p)` → `Rejected`, `p`; `None` → `Ok`, `""`). Add a `pub(super) fn github_rejection_of(&self, login)` in `auth_service/vault.rs` beside `vault_state_of`. Gate: `./test -p tddy-github`.
3. **tddy-agent-launch** `session_acting_identity.rs`: in `vault_store()`, `vaults` is `None` →
   `NoVaultsConfigured`; `vault_key` empty → `NoSignIn`. In `default_provider_account` add
   `Err(SessionIdentityRefusal::NoSignIn)` to the `Ok(None)` arm. Implement
   `report_github_rejection`: if `vaults` is `Some` and `(self.subject_of)(&self.vault_key)` is
   `Some(subject)`, call `vaults.record_github_rejection(&subject, problem)`. In `acting_token`,
   before resolving, if the owner has a recorded rejection return `Err(GithubRejected(problem))`.
   Gate: `./test -p tddy-agent-launch`.
4. **tddy-daemon-rpc** `exec_tool/work_queue_tools/` (and `work_item_git_tools/git_work.rs:127`):
   where a GitHub call made with a vault token returns `Err(e)`, if
   `tddy_github::github_rest_common::is_rejected_credential(&e)` call
   `self.identity.report_github_rejection(&e)` (keep returning the error). Not for `local_gh`
   projects (host `gh` token, not the vault's). Also the work-queue PR-status refresh path
   (`work_queue/pr_status.rs`) if it uses a vault token. Gate: `./test -p tddy-daemon-rpc`.
5. **tddy-web** `src/app/auth/useAuth.ts`: store `githubCredentialProblem` from `GetAuthStatus`
   (`status.githubCredentialState === GitHubCredentialState.GITHUB_CREDENTIAL_STATE_REJECTED ? status.githubCredentialProblem : ""`)
   in `establishSession` and in a new effect that, while authenticated, calls `getAuthStatus` every
   60 000 ms and on `window` `focus`, clearing both on unmount/logout. Pass it through the auth
   port (`packages/tddy-web` builds the `AuthPort` from this state).
6. **tddy-workspace-web** `src/signin/UserAvatar.tsx`: per D7 with the test ids the page object
   names — `user-profile-attention` (text `!`), `github-signin-again-tooltip` (`role="alert"`, text
   contains "Sign in again" and the problem), `github-signin-again-action` (calls `onLogout`),
   `github-signin-again-dismiss` (×, `aria-label="Dismiss"`), `profile-menu-github-problem` (in the
   menu). `const [dismissed, setDismissed] = useState<string | null>(null)`; tooltip shows when
   `problem && dismissed !== problem`. Gate: the one spec,
   `bun run cypress:component -- --spec cypress/component/UserAvatarSignInAgainAcceptance.cy.tsx`.
7. Docs at wrap: fold the PRD into `docs/ft/web/app-shell.md` and add a § to
   `docs/ft/daemon/session-auth.md`; changelog entries.
