import type { Transfer } from "nitro-ui-iroh-send";

import { averageSpeed } from "utils/averageSpeed";
import { formatBytes } from "utils/formatBytes";

/** A finished transfer, as the numbers the post quotes: size, time, average speed, and whether it was picked up. */
export const describeDone = (transfer: Transfer) => {
  const speed = averageSpeed(transfer);
  const size = formatBytes(transfer.size);
  if (speed === undefined) {
    return size;
  }
  if (transfer.drops > 0) {
    const times =
      transfer.drops === 1 ? "a drop" : `${transfer.drops.toString()} drops`;
    return `${size} · ${formatBytes(speed)}/s · picked up after ${times}`;
  }
  const seconds = (transfer.movingMilliseconds / 1000).toFixed(1);
  return `${size} in ${seconds} s · ${formatBytes(speed)}/s`;
};
