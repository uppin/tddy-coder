# Accounts screen

The **Accounts** screen at `#/accounts` shows the accounts a daemon keeps for the signed-in person —
GitHub today, other providers as they are added — grouped by provider. From it a person can
**rename** an account, **remove** one, or **add** another. It is reached from the hamburger menu, between **Hosts** and
**VMs**, and by direct URL.

## Why it exists

A daemon keeps linked credentials in the person's encrypted **credential vault**
([session auth § GitHub access-token retention](../daemon/session-auth.md)). Without this screen
nobody could see what is in it: an assignment of an account to a project would have nothing to choose
from, a revoked account could never be removed, and a vault that is locked or not created yet would
surface only as git operations failing later, unexplained.

## What a row shows

Per account: the **label** a person chose, the provider's own identifier for the account (the
**subject**, e.g. a GitHub login), and a note when no usable credential is stored. The account the **session was established with** carries
a marker, and has no remove control: removing it is refused because the vault's key derives from it
([Account linking](../daemon/account-linking.md#the-sessions-account-cannot-be-removed)).

**No secret ever reaches the screen.** The service has no field that could carry one and no method
that returns one; whether a credential is present is a single yes/no.

## Four outcomes, never collapsed

| The daemon's answer | What the screen says |
|---|---|
| the vault is open and holds nothing | no accounts are linked yet, and that an account appears once linked from its provider |
| no vault exists yet | you have no credential vault on this daemon yet; choosing a passphrase creates one, in the prompt the dashboard shows over every screen |
| a vault exists and is not unlocked on this daemon | your vault is locked; unlock it with your passphrase — nothing in it is lost |
| the vault could not be read | the reason, as the daemon gave it |

These are different facts with different remedies, and showing a locked or missing vault as an empty
list would lead a person to re-link accounts they already have. The screen asks for no passphrase
itself: the app-wide vault prompt does, and reloading the page brings it back after "Not now".
That prompt offers a passphrase field only on the daemon's own machine; on a dashboard opened over
the LAN it names where the passphrase is accepted instead — Tddy Desktop, or the dashboard at
localhost on the daemon's host — because the daemon refuses a passphrase that arrives from elsewhere.

## Actions

- **Rename** changes only the label. The account's identity never changes, so anything that refers
  to the account — such as a project's assigned account — survives a rename. Renaming an account
  that is not linked is refused as not found.
- **Remove** forgets one account's credential, after a confirmation. The rest stay.
- A failed rename or removal is reported beside the list, which stays as it was.

### Add account

Each provider group offers **Add account**. Pressing it begins one attempt (pressing it twice in a row
starts only one), and the screen shows the **code** to type and **where to type it**. It waits the
interval the daemon named before the first check, then checks again one interval later for as long as
nobody has approved. The attempt ends in one of:

- **Linked** — the account joins the provider's group; the session marker stays where it was and
  nobody is signed in or out.
- **Refused** — the person denied it at the provider.
- **Expired** — the code outlived its window.
- **Vault locked** — the approval had nowhere to go; stated as that, not as a refusal.
- **Could not begin / gave up** — the daemon's reason is shown. One failed check in transit is retried;
  several in a row end the attempt.

Leaving the page stops the checking. While nobody has approved, the code stays on screen. See
[Account linking](../daemon/account-linking.md).

The control is shown for every provider group, including on a daemon that wired no linking (a stub
GitHub provider); there the daemon refuses the request and the screen shows its reason.

### Connect API key

**Connect API key** adds a model-provider account — Meta, Fireworks, Baseten, Modal, or an
OpenAI- or Anthropic-compatible endpoint — from a pasted key. The form asks for the provider, a
label and the key, plus a base URL only for a provider whose endpoint is per deployment. The daemon
checks the key by listing the endpoint's models before storing anything: a key it rejects is refused
with the provider's reason and nothing is added; a working one joins its provider's group. The key
is never shown again. A provider account's row shows its provider and the protocols it serves, and
**Models** lists what its endpoint serves. **Default for** marks the account as the person's default
for Claude CLI, OpenCode CLI and/or Muse Code sessions: a session of that type that names no account runs on it,
and the New-session form starts with it selected. Saving a harness another account held moves it, and
both rows update; a harness the account cannot drive is refused with the daemon's reason. See
[Provider accounts § A person's default per harness](../daemon/provider-accounts.md#a-persons-default-per-harness).

### Connect Coder

**Connect Coder** adds a [Coder](https://github.com/coder/coder) deployment from its URL and a
session token. The form asks for the deployment URL, the token and a label; the token field is
a password field. The daemon asks the deployment who the token belongs to before storing
anything: a token it rejects is refused with the deployment's reason beside the form, with what
was typed kept, and a working one joins the **Coder** group under the deployment's username.
The token is never shown again. See
[Provider accounts § Coder accounts](../daemon/provider-accounts.md#coder-accounts).

## Scope and access

- The list is the signed-in person's own vault on the **selected daemon**; it is refused, not shown
  empty, when the session token names no signed-in session.
- The screen is available on every connection — it is plain daemon RPC, not media or presence, so it
  is not [capability-gated](../../../packages/tddy-web/docs/capability-gating.md).
- A daemon without `auth_storage` keeps no credentials and does not offer the service.
- On a daemon whose GitHub provider is a **stub** (demo), a stub login retains no credential, so no
  vault is created by signing in and the screen reports that none exists yet.

## Related

- [App shell § Navigation menu](app-shell.md#navigation-menu)
- [Provider accounts](../daemon/provider-accounts.md)
- [Cross-daemon session authentication](../daemon/session-auth.md)
- Implementation: [tddy-workspace-web accounts screen](../../../packages/tddy-workspace-web/docs/accounts-screen.md),
  [tddy-accounts service](../../../packages/tddy-accounts/docs/accounts-service.md)
