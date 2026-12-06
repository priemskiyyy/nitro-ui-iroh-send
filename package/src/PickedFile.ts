import type { z } from "zod";

import type { PICKED_FILE } from "./schemas";

/** A file ready to send: a copy of the app's own, which the node takes over, and its type. */
export type PickedFile = z.infer<typeof PICKED_FILE>;
