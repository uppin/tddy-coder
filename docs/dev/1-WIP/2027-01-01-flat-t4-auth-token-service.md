# flat-t4 n33b: the daemon's auth is handed its token service (#flat-t4 33b)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-auth` stops naming `tddy-service`. It takes the protocol from `tddy-service-interface`, and the one implementation it
  used, `TokenServiceImpl`, from the program that builds the daemon.
- `build_token_service_entry` gets a fourth argument, the function that builds a mint behind a gate. `tddy-daemon-auth` still builds the gate and
  passes it in, so a caller cannot leave it out.
- `TokenProvider` and `SessionTokenAuthenticator` move from `tddy-service` to `tddy-service-interface`.
- No behaviour change: same gates, order, messages, TTL and wire coordinates.

## Rows cut

| Row | From | To |
|---|---|---|
| P104 | `tddy-daemon-auth` | `tddy-service` |

## What earlier PRs left (checked on `a63356a37`)

- #1628 (n33) moved a daemon's session tokens to a library and left P104. Its changeset asks for "a port for the gated token mint, with the gate
  a required argument". This node does that.
- #1631 (n54b) took `tddy-coder` off `TokenProvider` and named `tddy-service-interface` as the home of both items. Neither has moved.
- `TokenServiceImpl` has two production users: `tddy-daemon-auth` (gated) and `tddy-coder-cli`, a wiring node (open).
- Of what `tddy-daemon-auth` takes from `tddy-service`, only `TokenServiceImpl`, `TokenProvider` and `SessionTokenAuthenticator` are defined there.
  The rest is re-exported from `tddy-service-interface`.

## Boundaries

- No new package, port trait, external crate or allowlist row.
- Edges: `tddy-daemon-auth` swaps `tddy-service` for `tddy-service-interface`. `tddy-daemon`, `tddy-coder-cli` and `tddy-livekit-compat-tests`, all wiring
  nodes, gain `tddy-service-interface`.
- `TokenServiceImpl`, its identity rules and its unit tests stay in `tddy-service/src/token_service.rs`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.
- Size (production / tests): `tddy-daemon-auth` 1,389 / 1,747, `tddy-service` 1,918 / 2,686, `tddy-service-interface` 594 / 1,433. About 15 lines
  move from the second to the third.

## Placement

**Streak:** `#flat-t4`, node 33b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/auth-token-service`

## Dependencies

None open. Shared files: with #1670, `Cargo.lock` only as far as its branch and lane show (neither its pushed files nor its local commits touch a source
file or manifest below; the root `Cargo.toml` and `BUILD.bazel`, which it edits, are not edited here). With #1686, `Cargo.lock` and the manifests of
`tddy-daemon`.

## Draft PR contract

- [x] Commit 1: this changeset and the two restructure plans.
- [x] Commit 2: `P104.json` is deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly that edge.
- No stubs are pushed.

## Green wave

Ready now. One lane, about 20 files.

## Plan

### 1. The two items move, by the engine

Two plans, because an apply of several operations can hang after the first one.

| Plan | Operation | `check --deep`, engine of `a63356a37` |
|---|---|---|
| `2027-01-01-flat-t4-auth-token-service.plan-1.jsonl` | `move_item` of `TokenProvider` and `SessionTokenAuthenticator` into a new module `tddy_service::token_minting` | no findings |
| `2027-01-01-flat-t4-auth-token-service.plan-2.jsonl` | `move_module_to_crate` of that module into `packages/tddy-service-interface` | no findings, on the tree plan 1 leaves; 16 callers re-pointed |

Run `restructure snapshot` on plan 2 after plan 1 is applied: its header names a file that does not exist before. The items move as they are:

```rust
// packages/tddy-service-interface/src/token_minting.rs
pub trait TokenProvider: Send + Sync + 'static {
    fn generate_token(&self, room: &str, identity: &str) -> Result<String, String>;
    fn ttl_seconds(&self) -> u64;
}
pub type SessionTokenAuthenticator = Arc<dyn Fn(&str) -> bool + Send + Sync>;
```

Build fixes by hand after the moves:

- `token_minting.rs`: plan 1 copies five `use` items and needs one (`std::sync::Arc`). Delete the others **before plan 2**, or the module
  appears to need `async-trait` and `crate::proto`. Give the module a doc line.
- `tddy-service/src/lib.rs`: delete the two `pub use` lines left for the moved items. Every caller names the interface by then.
- `token_service.rs`, `mod tests`: plan 1 adds a second import of `TokenProvider` beside `use super::*`; delete it if the build calls it unused.
- `rustfmt` the files the engine wrote: some inserted `use` lines are not indented.
- Check the manifests of the callers (`Cargo.toml` and `BUILD.bazel`), and grep for `token_service::*` and `token_minting::*`.

### 2. The factory

`packages/tddy-daemon-auth/src/auth.rs`:

```rust
pub fn build_token_service_entry<M: TokenServiceTrait>(
    config: &DaemonConfig,
    user_resolver: Option<&SessionUserResolver>,
    minter: Arc<dyn RoomTokenMinter>,
    gated_mint: impl FnOnce(MinterTokenProvider, SessionTokenAuthenticator) -> M,
) -> Option<ServiceEntry>
```

The body calls `gated_mint(MinterTokenProvider::new(minter, ROOM_TOKEN_TTL), authenticate)` where it calls `TokenServiceImpl::authenticated` today. `CommonRoomSwitch<M>`
is generic over the mint already and does not change: it applies the same gate in front, so a factory that ignored its gate would still not serve
an unauthenticated caller. The doc comment says what a factory owes: the gate, and the refusal of daemon identities.

Every caller adds one argument, `tddy_service::TokenServiceImpl::authenticated`:

| Caller | Calls |
|---|---|
| `tddy-daemon/src/runtime/identity.rs` | 1, the only production one |
| `tddy-daemon-auth/whole/wiring-tests/tests/token_mint_acceptance.rs` | 3 |
| `…/token_service_acceptance.rs`, `…/cross_crate_session_token_acceptance.rs` | 1 each |

### 3. The protocol paths of `tddy-daemon-auth`

By hand: `use` lines and paths only.

| File | Today | Becomes |
|---|---|---|
| `auth.rs` | `tddy_service::proto::{auth, token}`, `participant_identity`, `TokenServiceServer` | `tddy_service_interface::…`; the server is `proto::token::TokenServiceServer` |
| `auth/entry_parts.rs` | `tddy_service::LiveKitTokenServiceServer` | `tddy_service_interface::proto::auth::LiveKitTokenServiceServer` |
| `local_token.rs` | `tddy_service::proto::local_token`, `LocalTokenServiceServer` | `tddy_service_interface::proto::local_token::…` |
| `auth.rs`, `token_provider.rs` | doc links to `tddy_service::…` | the interface |

The interface's root does not re-export these three servers; name them by module rather than add re-exports. `LocalTokenServiceServer` also exists in
`proto::tonic_local_token`, which is the other transport's.

Afterwards `grep -rn 'tddy_service::' packages/tddy-daemon-auth/{src,tests}` finds nothing.

### 4. Manifests and docs

- `tddy-daemon-auth/{Cargo.toml,BUILD.bazel}`: `tddy-service` out, `tddy-service-interface` in. `whole/wiring-tests` keeps `tddy-service`.
- `Cargo.lock` by `//:crates_repin`; no new external crate.
- `tddy-daemon-auth/docs/auth-service.md`, `tddy-service-interface/docs/architecture.md` (it says both items stayed in `tddy-service`),
  `tddy-daemon-extensions/docs/extension-ports.md`, through the wrap.
- `tddy-daemon-auth/docs/code-issues/oversized-file-auth.md`: measure `auth.rs` (579, budget 500) again. It should stay within a few lines. The split is not
  part of this node.

### Tests

No suite moves and no assertion changes. What holds the behaviour today:

- refused before anything else, when the daemon can verify no token: `token_mint_acceptance`;
- no entry without API credentials: the same suite;
- the identity rules and the order of the gates: unit tests of `token_service.rs`;
- the TTL and the injected minter: `tddy-daemon-auth/tests/token_minting_port.rs`.

Before a push: the lost-tests check; `bazel test` on `:all` of `tddy-daemon-auth`, its `session-tokens` and `whole/wiring-tests`, `tddy-service`, `tddy-service-interface`,
`tddy-coder-cli` and, in batches, `tddy-daemon`; `token_service_livekit` against the shared LiveKit server; `//tools/flat-dependencies:all`;
`scripts/run-ci-script-checks.sh`.

## Decisions

- **A factory function as the port.** What crosses the edge is one constructor call, and the contract of its result, the generated `TokenService` trait, is in the
  interface already. A trait for it would add a name, an implementation and a test double. Leaving it out does not compile.
- **The gate stays in `tddy-daemon-auth`.** Rejected: taking a finished mint. The wiring would then apply the login rule, and
  `TokenServiceImpl::unauthenticated` would fit the same argument.
- **Rejected: moving the service entry to the wiring.** The common-room switch and the login gate are decisions of the domain, which a
  wiring node may not hold.
- **Rejected: `TokenServiceImpl` as a library part, the shape of #1628.** It implements a generated trait of `tddy-service-interface`, and a library may not
  depend on an interface. It also decides who may have a token.
- **Rejected: `TokenServiceImpl` in `tddy-daemon-auth`.** `tddy-coder-cli` uses its open form, so the coder would link the daemon's auth, and two test files of
  `tddy-service` would gain an edge no row permits.
- **`TokenProvider` and `SessionTokenAuthenticator` go to the interface**, as #1631 decided: a port trait and the type of a gate, with no logic.
- **No re-export is left in `tddy-service` for the two items.** The engine re-points the callers, so none needs it.
- **Self-review of the contract:** one row, one edge. Each name `tddy-daemon-auth` takes from `tddy-service` has an end in steps 1 to 3. The shape of the factory signature
  was compiled on its own with stand-in types, `TokenServiceImpl::authenticated` passed as the argument. Plan 1 was applied as a trial to check plan 2, then undone; its build gate
  did not finish. Plan 2 was not applied.

## TODO

- [ ] Step 1, with the engine.
- [ ] Steps 2 and 3.
- [ ] Step 4; guard green with the row gone; changelog entries.
