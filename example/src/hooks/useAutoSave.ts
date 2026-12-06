import { useEffect, useState } from "react";
import type { Transfer } from "nitro-ui-iroh-send";

import { NODE } from "constants/NODE";
import type { Save } from "types/Save";

/** Saves each file as it arrives whole, as AirDrop does, and says where each went, by transfer id. */
export const useAutoSave = (transfers: Transfer[]) => {
  const [saves, setSaves] = useState<Record<string, Save>>({});

  useEffect(() => {
    for (const transfer of transfers) {
      if (!isWaitingToSave(transfer, saves)) {
        continue;
      }
      const { id } = transfer;
      setSaves((current) => ({ ...current, [id]: { state: "SAVING" } }));
      NODE.save(transfer).then(
        (destination) => {
          setSaves((current) => ({
            ...current,
            [id]: { state: "SAVED", destination },
          }));
        },
        () => {
          setSaves((current) => ({ ...current, [id]: { state: "FAILED" } }));
        }
      );
    }
  }, [transfers, saves]);

  return saves;
};

const isWaitingToSave = (transfer: Transfer, saves: Record<string, Save>) => {
  if (transfer.direction !== "INCOMING" || transfer.state !== "DONE") {
    return false;
  }
  return transfer.path !== null && saves[transfer.id] === undefined;
};
