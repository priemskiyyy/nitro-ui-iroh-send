import type { z } from "zod";

import type { TRANSFER } from "./schemas";

/**
 * A file on its way to or from a phone nearby. `bytes` counts what's hashed while it's `PREPARING`, then what the
 * receiver has. `path` is where a received file is, once it's `DONE`, until it's saved. `movingMilliseconds` and
 * `movedBytes` count only while bytes move, since the app opened: a pause doesn't slow the average speed, and what
 * was on the disk from before doesn't speed it up. `drops` counts the times the link dropped or the app closed.
 */
export type Transfer = z.infer<typeof TRANSFER>;

export type TransferState = Transfer["state"];

export type Direction = Transfer["direction"];
