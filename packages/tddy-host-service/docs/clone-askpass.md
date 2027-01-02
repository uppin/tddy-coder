# The key-passphrase prompt asker (tddy-host-service)

The daemon's end of a key passphrase: the prompt, the wait and the decrypt behind every load the key
loader (`tddy-ssh-key`) runs. Product behaviour:
[cloning over SSH](../../../docs/ft/daemon/clone-ssh-passphrase.md). The same prompt registry and host
keypair as [`AddHostKey`](host-add-key.md) carry the question; this module is a trigger for it.

## The modules (`src/askpass/`)

| Module | Holds |
|---|---|
| `endpoint.rs` | `AskpassEndpoint`: raises the prompt, waits and decrypts |
| `outcome.rs` | `AskpassOutcome`, `Passphrase` — re-exported from `tddy-ssh-key`, which owns them |
| `operator_passphrase.rs` | the endpoint as the loader's `OperatorPassphrase` port |

There is no loopback route: the loader carries the passphrase to `ssh-add`'s stdin itself, so the
daemon binds no listener for askpass and the wire has no askpass messages.

## One ask, one prompt

1. A `PromptKind::SshKeyPassphrase` prompt is issued for the one GitHub user the ask names, with the
   subject shown as it is (a key path, on the machine it lives on), and its answer handoff is claimed
   immediately — issuing puts it on the feed, so a browser may answer at once.
2. The wait is bounded by the prompt's own lifetime, and — for the fixed-lifetime direct ask,
   `ask_operator` — by `answer_window` (the prompt's 120-second lifetime by default; shorter only in
   tests). The loader's asks are bounded by the request's own wait alone (`PromptWait::AtStart` is
   120 s, `MidSession` 600 s, `Within(d)` exactly `d` — what a session start bounds its asks to):
   the prompt lives exactly as long as the ask says. No answer is `Expired`. An ask dropped while it
   waits — its start was cancelled or ran out of time — withdraws its prompt
   (`HostPromptRegistry::withdraw`, through a drop guard disarmed once the wait returns): it leaves
   the feed, a late answer is `UnknownPrompt`, and the lifecycle sink hears it resolved
   `Cancelled`. An answered or unknown prompt is not withdrawn.
3. The ciphertext is decrypted by the host keypair on the blocking pool and returned as
   `AskpassOutcome::Answer(Passphrase)`. A failed decrypt is `Refused` with a reason that holds no secret.

The prompt is per ask. The loader retries a rejected passphrase by asking again — a wrong passphrase
comes back as a new `ssh-add` failure, which the loader classifies from `ssh-add`'s own words on the
load's stderr — and says so in the subject it asks under.

## The loader's operator

`impl tddy_ssh_key::OperatorPassphrase for AskpassEndpoint` raises the prompt through
`HostPromptRegistry::issue_with(PromptIssue)` — issued_for, kind, subject, the request's `wait.ttl()`
as its lifetime, and the request's `PromptContext` (the session and the operation) carried as far as
the registry, which stores it nowhere in this change. The answer comes back decrypted, as the loader's
`AskpassOutcome`.

`AskpassEndpoint::ask_operator(operator, subject)` is the fixed-lifetime form (the prompt's own
120-second lifetime, bounded by `answer_window`), for a direct ask that carries no request.

## The passphrase

`Passphrase` holds the plaintext until dropped, zeroes it with volatile writes on drop, compares with
`&[u8]`, and prints as `Passphrase(<redacted>)`. Nothing here logs an answer, a key path or a prompt text;
the log carries outcomes only.

## Wiring

`tddy-daemon`'s runtime builds one `AskpassEndpoint` over the `host_prompts` registry and the keypair
`HostServiceImpl` publishes (`askpass_prompt_asker` — no listener to bind), and installs it on the
session host (`with_askpass_endpoint`), whence it reaches `LaunchSessions.askpass`. It has to be those
instances: a prompt raised on another registry would never reach `StreamHostPrompts`. A host not built
by the daemon runtime has none, and its SSH clones settle their keys failing fast.

## Testing

`tests/askpass_prompt_rpc.rs` (the prompt is raised for the operator who is asked; an unanswered ask
ends as expired promptly; the answer is in no log line or `Debug` output; the loader's operator ask
carries the request's wait — a mid-session prompt lives ten minutes and a start prompt two). The real
`git`, `ssh`, `sshd` and `ssh-agent` run in `tddy-agent-launch/whole/wiring-tests/tests/clone_askpass_acceptance.rs`,
where the loader asks this endpoint and loads the key with the passphrase on the helper's stdin.

## See also

- [host-add-key.md](host-add-key.md) — the prompt registry, the keypair and the answer's encryption
- [`packages/tddy-askpass/README.md`](../../tddy-askpass/README.md) — the stdin relay
- [`packages/tddy-spawn/docs/clone-ssh-environment.md`](../../tddy-spawn/docs/clone-ssh-environment.md) — the
  environment a settled clone is given
- [`packages/tddy-ssh-key/`](../../tddy-ssh-key/) — the loader
