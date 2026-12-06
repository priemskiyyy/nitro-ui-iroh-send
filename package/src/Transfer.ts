import type { z } from "zod";

import type { TRANSFER } from "./schemas";

/**
 * A file on its way to or from a phone nearby. `bytes` counts what's hashed while it's `PREPARING`, then what the
 * receiver has. `path` is where a received file is, once it's `DONE`, and `milliseconds` how long it took, from
 * acceptance to the last byte.
 */
export type Transfer = z.infer<typeof TRANSFER>;

export type TransferState = Transfer["state"];

export type Direction = Transfer["direction"];
