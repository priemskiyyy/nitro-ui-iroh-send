import type { SaveDestination } from "nitro-ui-iroh-send";

import type { Save } from "types/Save";
import { assertUnreachable } from "utils/assertUnreachable";

const DESTINATION_NAMES = {
  PHOTOS: "Photos",
  FILES: "Files",
  MOVIES: "Movies",
  PICTURES: "Pictures",
  DOWNLOADS: "Downloads",
} satisfies Record<SaveDestination, string>;

/** Where a received file went, in a line. */
export const describeSave = (save: Save) => {
  if (save.state === "SAVING") {
    return "Saving…";
  }
  if (save.state === "SAVED") {
    return `Saved to ${DESTINATION_NAMES[save.destination]}`;
  }
  if (save.state === "FAILED") {
    return "Couldn't save it: it stays in the app until you clear it";
  }
  return assertUnreachable(save);
};
