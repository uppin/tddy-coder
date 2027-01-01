# 2026-12-31 — A prompt sent while the agent answers starts the next chat turn

- **Free prompting**: a prompt sent before the agent's turn has ended joins the inbox and starts the next turn when this one ends. Such a prompt used to stay in the inbox for good, because the inbox was emptied only when a workflow completed and a chat never completes.
- **Order**: one queued prompt per turn, oldest first, with the `[QUEUED]` instruction prefix the inbox already uses.
- **Questions with options** are still answered by the operator only.

See [workflow recipes § FreePromptingRecipe](../workflow-recipes.md#freepromptingrecipe).
