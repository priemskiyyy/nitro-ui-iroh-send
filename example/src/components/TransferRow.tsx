import type React from "react";
import type { Transfer } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import ProgressBar from "components/ProgressBar";
import TransferActions from "components/TransferActions";
import { useColors } from "hooks/useColors";
import type { Palette } from "types/Palette";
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
  const colors = useColors();
  const { direction, peerName, name, size, bytes, state } = transfer;
  const progress = size === 0 ? 0 : bytes / size;

  return (
    <View
      layout={{ gap: 8, padding: 14 }}
      style={{ background: colors.CARD, cornerRadius: 14 }}
    >
      <Text fontSize={13} fontWeight="medium" color={colors.INK_SOFT}>
        {direction === "INCOMING" ? `From ${peerName}` : `To ${peerName}`}
      </Text>
      <Text
        fontSize={17}
        fontWeight="semibold"
        color={colors.INK}
        numberOfLines={1}
      >
        {name}
      </Text>
      <Text fontSize={14} color={colorOf(state, colors)}>
        {describeTransfer(transfer)}
      </Text>
      {save === undefined ? null : (
        <Text fontSize={14} fontWeight="medium" color={colors.DONE}>
          {describeSave(save)}
        </Text>
      )}
      <ProgressBar progress={progress} color={colorOf(state, colors)} />
      <TransferActions transfer={transfer} />
    </View>
  );
};

const colorOf = (state: Transfer["state"], colors: Palette) => {
  if (state === "PREPARING" || state === "OFFERED") {
    return colors.INK_SOFT;
  }
  if (state === "TRANSFERRING") {
    return colors.ACCENT;
  }
  if (state === "PAUSED") {
    return colors.PAUSED;
  }
  if (state === "DONE") {
    return colors.DONE;
  }
  if (state === "DECLINED" || state === "CANCELLED" || state === "FAILED") {
    return colors.FAILED;
  }
  return assertUnreachable(state);
};

export default TransferRow;
