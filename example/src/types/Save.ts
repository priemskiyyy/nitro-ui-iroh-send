import type { SaveDestination } from "nitro-ui-iroh-send";

/** Where a received file is on its way out of the app's folder. */
export type Save =
  | { state: "SAVING" }
  | { state: "SAVED"; destination: SaveDestination }
  | { state: "FAILED" };
