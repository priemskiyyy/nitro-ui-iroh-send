import type { Transfer } from "nitro-ui-iroh-send";

/** Bytes a second while bytes moved, pauses left out, or undefined if nothing moved. */
export const averageSpeed = (transfer: Transfer) =>
  transfer.movingMilliseconds === 0
    ? undefined
    : (transfer.movedBytes * 1000) / transfer.movingMilliseconds;
