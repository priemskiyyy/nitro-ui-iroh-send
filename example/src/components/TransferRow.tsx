import type React from "react";
import type { Transfer } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import ProgressBar from "components/ProgressBar";
import TransferActions from "components/TransferActions";
import { COLORS } from "constants/COLORS";
import type { Save } from "types/Save";
import { assertUnreachable } from "utils/assertUnreachable";
import { describeSave } from "utils/describeSave";
import { describeTransfer } from "utils/describeTransfer";

type TransferRowProps = {
  transfer: Transfer;
  save: Save | undefined;
};

const TransferRow: React.FunctionComponent<TransferRowProps> = ({
  transfer,
  save,
}) => {
  const { direction, peerName, name, size, bytes, state } = transfer;
  const progress = size === 0 ? 0 : bytes / size;

  return (
    <View
      layout={{ gap: 8, padding: 14 }}
      style={{ background: COLORS.CARD, cornerRadius: 14 }}
    >
      <Text fontSize={13} fontWeight="medium" color={COLORS.INK_SOFT}>
        {direction === "INCOMING" ? `From ${peerName}` : `To ${peerName}`}
      </Text>
      <Text
        fontSize={17}
        fontWeight="semibold"
        color={COLORS.INK}
        numberOfLines={1}
      >
        {name}
      </Text>
      <Text fontSize={14} color={colorOf(state)}>
        {describeTransfer(transfer)}
      </Text>
      {save === undefined ? null : (
        <Text fontSize={14} fontWeight="medium" color={COLORS.DONE}>
          {describeSave(save)}
        </Text>
      )}
      <ProgressBar progress={progress} color={colorOf(state)} />
      <TransferActions transfer={transfer} />
    </View>
  );
};

const colorOf = (state: Transfer["state"]) => {
  if (state === "PREPARING" || state === "OFFERED") {
    return COLORS.INK_SOFT;
  }
  if (state === "TRANSFERRING") {
    return COLORS.ACCENT;
  }
  if (state === "PAUSED") {
    return COLORS.PAUSED;
  }
  if (state === "DONE") {
    return COLORS.DONE;
  }
  if (state === "DECLINED" || state === "CANCELLED" || state === "FAILED") {
    return COLORS.FAILED;
  }
  return assertUnreachable(state);
};

export default TransferRow;
