/**
 * Pure reducer for terminal control state.
 *
 * Folds TerminalControlEvent stream events (snapshot + live deltas) into a view
 * of whether the current screen is the controller of a session's terminals.
 */

export interface TerminalControlState {
  isController: boolean;
  holderScreenId: string;
  /** Why the last attempt to take the lease failed while its holder was unknown — an RPC
   *  failure or the claim's timeout. Cleared once a claim is granted or a holder is named;
   *  an empty `holderScreenId` with a `failure` is "nobody holds it and this screen could not
   *  take it", which the control toast says instead of naming a phantom holder. */
  failure: string | null;
}

export interface TerminalControlEventData {
  holderScreenId: string;
  youAreController: boolean;
}

export const initialTerminalControlState: TerminalControlState = {
  isController: false,
  holderScreenId: "",
  failure: null,
};

export function applyTerminalControlEvent(
  state: TerminalControlState,
  event: TerminalControlEventData,
): TerminalControlState {
  return {
    isController: event.youAreController,
    holderScreenId: event.holderScreenId,
    // A named holder supersedes whatever the last failed claim was about; a feed reporting the
    // lease free does not — the screen is still trying to take it, and why it last failed stands.
    failure: event.holderScreenId !== "" ? null : state.failure,
  };
}
