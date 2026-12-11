/** The Desktop shutdown dialog (`#hard-stop` 5/5). */
import { byTestId, SHUTDOWN_DIALOG_TEST_IDS as ids } from "../testIds";

export const shutdownDialogPage = {
  dialog: () => byTestId(ids.dialog),
  progress: () => byTestId(ids.progress),
  summary: () => byTestId(ids.summary),
  listToggle: () => byTestId(ids.listToggle),
  rows: () => byTestId(ids.row),
  forceQuit: () => byTestId(ids.forceQuit),
};
