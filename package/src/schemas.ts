import { z } from "zod";

/** A phone nearby, as the native side reports what discovery found. Its name came from the other phone. */
export const PHONE = z.object({ id: z.string().min(1), name: z.string() });

export const PHONES = z.array(PHONE);

/** A transfer, as the Rust node reports it. Its file's name, type and sender came from the sending phone. */
export const TRANSFER = z.object({
  id: z.string().min(1),
  direction: z.enum(["INCOMING", "OUTGOING"]),
  peer: z.string(),
  peerName: z.string(),
  name: z.string(),
  size: z.number().int().nonnegative(),
  mimeType: z.string(),
  sender: z.string(),
  state: z.enum([
    "PREPARING",
    "OFFERED",
    "TRANSFERRING",
    "PAUSED",
    "DONE",
    "DECLINED",
    "CANCELLED",
    "FAILED",
  ]),
  bytes: z.number().int().nonnegative(),
  bytesPerSecond: z.number().int().nonnegative(),
  path: z.string().nullable(),
  movingMilliseconds: z.number().int().nonnegative(),
  movedBytes: z.number().int().nonnegative(),
  drops: z.number().int().nonnegative(),
});

export const TRANSFERS = z.array(TRANSFER);

/** A file the native side copied in from a picker, or wrote for a test. */
export const PICKED_FILE = z.object({
  path: z.string().min(1),
  mimeType: z.string(),
});
