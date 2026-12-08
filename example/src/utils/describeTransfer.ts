import type { Transfer } from "nitro-ui-iroh-send";

import { assertUnreachable } from "utils/assertUnreachable";
import { describeDone } from "utils/describeDone";
import { formatBytes } from "utils/formatBytes";
import { formatTimeLeft } from "utils/formatTimeLeft";

/** A transfer's state in a line. */
export const describeTransfer = (transfer: Transfer): string => {
  const { state, bytes, size, bytesPerSecond, peerName, direction } = transfer;
  const progress = `${formatBytes(bytes)} of ${formatBytes(size)}`;
  if (state === "PREPARING") {
    return `Getting it ready · ${progress}`;
  }
  if (state === "OFFERED") {
    return direction === "INCOMING"
      ? `${formatBytes(size)} · accept to receive it`
      : `${formatBytes(size)} · waiting for ${peerName} to accept`;
  }
  if (state === "TRANSFERRING") {
    // No speed yet, or none since the link went quiet: the bytes alone say so.
    return bytesPerSecond === 0
      ? progress
      : `${progress} · ${formatBytes(bytesPerSecond)}/s · ${formatTimeLeft((size - bytes) / bytesPerSecond)}`;
  }
  if (state === "PAUSED") {
    // A sender closed and opened again knows how far the receiver got only once it asks for the rest.
    return bytes === 0
      ? `Paused · waiting for ${peerName}`
      : `Paused at ${progress} · waiting for ${peerName}`;
  }
  if (state === "DONE") {
    return describeDone(transfer);
  }
  if (state === "DECLINED") {
    return direction === "INCOMING" ? "You declined" : `${peerName} declined`;
  }
  if (state === "CANCELLED") {
    return "Cancelled";
  }
  if (state === "FAILED") {
    return "Failed: out of reach, out of space, or the data didn't match";
  }
  return assertUnreachable(state);
};
