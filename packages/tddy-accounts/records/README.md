# tddy-accounts-records

Flat-dependency class: `library`.

The rules that turn vault records into an identity or a provider account: the metadata keys a linked
account is read by, which account a project uses at a provider, the commit identity and token it
acts with, the GitHub host of a remote, and how a record spells a model-provider account. Everything
answers from its arguments: it keeps nothing and does no I/O.

The vault, linking and `accounts.AccountsService` are `tddy-accounts`'s.

## Test

```bash
scripts/bazel-run.sh test //packages/tddy-accounts/records:all
```
