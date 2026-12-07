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
    const speed = `${formatBytes(bytesPerSecond)}/s`;
    return bytesPerSecond === 0
      ? `${progress} · ${speed}`
      : `${progress} · ${speed} · ${formatTimeLeft((size - bytes) / bytesPerSecond)}`;
  }
  if (state === "PAUSED") {
    return `Paused at ${progress} · waiting for ${peerName}`;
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
