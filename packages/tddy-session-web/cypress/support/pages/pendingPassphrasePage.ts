/**
 * Page object for a session's pending key passphrase (`#key-unlock` 2/7): the drawer row's attention
 * item and the session view's banner — one component, `PendingPassphraseItem`, in two places.
 *
 * The dialog it opens is the Hosts screen's, so its selectors are `hostPassphraseDialogPage`'s.
 */

import { byTestId } from "../testIds";

/** Where the item is rendered. */
export type PendingPassphrasePlace = "row" | "banner";

const itemId = (place: PendingPassphrasePlace, sessionId: string) =>
  `session-pending-passphrase-${place}-${sessionId}`;
const unlockId = (place: PendingPassphrasePlace, sessionId: string) =>
  `session-pending-passphrase-unlock-${place}-${sessionId}`;

export const pendingPassphrasePage = {
  /** The item itself: present while the session waits on a passphrase. */
  item: (place: PendingPassphrasePlace, sessionId: string) =>
    byTestId(itemId(place, sessionId), { timeout: 5000 }),
  /** Its "Unlock key" control — offered only for a prompt this operator's feed carries. */
  unlock: (place: PendingPassphrasePlace, sessionId: string) =>
    byTestId(unlockId(place, sessionId), { timeout: 5000 }),
  /** Open the passphrase dialog from the item. */
  openDialog: (place: PendingPassphrasePlace, sessionId: string) => {
    byTestId(unlockId(place, sessionId), { timeout: 5000 }).click();
  },
};
