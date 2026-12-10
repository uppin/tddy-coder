# PRD: The new-session modal shows the start passphrase prompt

**Date**: 2026-12-10
**Type**: Bug fix (web)

## Summary

Starting a session from the project header's **New session** modal whose clone needs an SSH-key passphrase stalls for the prompt's 120-second lifetime with nothing on screen: the modal never mounts the start passphrase prompt the create-session form already shows. The fix mounts the **existing** prompt slot in the modal — same dialog, same prompt-id path as the inbox item and Desktop notification (#1188) — never a second dialog.

## Acceptance criteria

- [ ] While a modal start is in flight, the modal mounts `StartPassphrasePrompt` for the host doing the start, active only then; the passphrase dialog (the Hosts screen's, via `useHostPromptAnswer`) answers it.
- [ ] No new dialog, prompt feed, or answer path is added; with no start in flight no prompt stream opens.
