# tddy-accounts-records

Flat-dependency class: `library`.

The rules that turn vault records into an identity or a provider account: the metadata keys a linked
account is read by, which account a project uses at a provider, the commit identity and token it
acts with, the GitHub host of a remote, and how a record spells a model-provider account. Everything
answers from its arguments and keeps nothing.

It also holds the reads of an owner's vault over the `CredentialVaults` port (`open_vault_of`,
`records_of`, `stamp_account_identity`, with `AccountsError` and `refusal_of`): a vault is reached only
through the port the caller hands in, and the time of a stamp is an argument.

The vault, linking and `accounts.AccountsService` are `tddy-accounts`'s.

## Test

```bash
scripts/bazel-run.sh test //packages/tddy-accounts/records:all
```
