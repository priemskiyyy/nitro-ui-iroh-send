import type React from "react";
import type { Transfer } from "nitro-ui-iroh-send";
import { View } from "nitro-ui-renderer";

import Button from "components/Button";
import { NODE } from "constants/NODE";

type TransferActionsProps = {
  transfer: Transfer;
};

/** What can be done with a transfer now: answer an offer, stop one under way, or clear one that's over. */
const TransferActions: React.FunctionComponent<TransferActionsProps> = ({
  transfer,
}) => {
  const { id, state, direction } = transfer;
  const isOffer = direction === "INCOMING" && state === "OFFERED";

  return (
    <View layout={{ flexDirection: "row", gap: 10 }}>
      {isOffer ? (
        <Button
          label="Accept"
          tone="PRIMARY"
          onTap={() => {
            NODE.accept(id);
          }}
        />
      ) : null}
      {isOffer ? (
        <Button
          label="Decline"
          tone="PLAIN"
          onTap={() => {
            NODE.decline(id);
          }}
        />
      ) : null}
      {!isOffer && !IS_OVER[state] ? (
        <Button
          label="Cancel"
          tone="PLAIN"
          onTap={() => {
            NODE.cancel(id);
          }}
        />
      ) : null}
      {IS_OVER[state] ? (
        <Button
          label="Clear"
          tone="PLAIN"
          onTap={() => {
            NODE.forget(id);
          }}
        />
      ) : null}
    </View>
  );
};

const IS_OVER = {
  PREPARING: false,
  OFFERED: false,
  TRANSFERRING: false,
  PAUSED: false,
  DONE: true,
  DECLINED: true,
  CANCELLED: true,
  FAILED: true,
} satisfies Record<Transfer["state"], boolean>;

export default TransferActions;
