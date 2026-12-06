import type React from "react";
import type { Transfer } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { NODE } from "constants/NODE";
import { useTapGesture } from "hooks/useTapGesture";
import { assertUnreachable } from "utils/assertUnreachable";
import { formatBytes } from "utils/formatBytes";

type TransferRowProps = {
  transfer: Transfer;
};

const TransferRow: React.FunctionComponent<TransferRowProps> = ({
  transfer,
}) => {
  const accept = useTapGesture(() => {
    NODE.accept(transfer.id);
  });
  const decline = useTapGesture(() => {
    NODE.decline(transfer.id);
  });
  const progress = transfer.size === 0 ? 0 : transfer.bytes / transfer.size;
  const isOffer =
    transfer.direction === "INCOMING" && transfer.state === "OFFERED";

  return (
    <View
      layout={{ gap: 8, padding: 14 }}
      style={{ background: COLORS.CARD, cornerRadius: 14 }}
    >
      <Text fontSize={15} fontWeight="semibold" color={COLORS.INK}>
        {transfer.direction === "INCOMING"
          ? `${transfer.sender} → you`
          : "You → nearby"}
        : {transfer.name}
      </Text>
      <Text fontSize={13} color={COLORS.INK_SOFT}>
        {describe(transfer)}
      </Text>
      <View
        layout={{ height: 6, flexDirection: "row" }}
        style={{ background: COLORS.LINE, cornerRadius: 3 }}
      >
        <View
          layout={{ flex: progress }}
          style={{
            background: transfer.state === "DONE" ? COLORS.DONE : COLORS.ACCENT,
            cornerRadius: 3,
          }}
        />
        <View layout={{ flex: 1 - progress }} />
      </View>
      {isOffer ? (
        <View layout={{ flexDirection: "row", gap: 10 }}>
          <View
            layout={{ flex: 1, alignItems: "center", padding: 10 }}
            style={{ background: COLORS.ACCENT, cornerRadius: 10 }}
            gestureRecognizers={accept}
          >
            <Text fontSize={15} fontWeight="semibold" color={COLORS.WHITE}>
              Accept
            </Text>
          </View>
          <View
            layout={{ flex: 1, alignItems: "center", padding: 10 }}
            style={{ background: COLORS.LINE, cornerRadius: 10 }}
            gestureRecognizers={decline}
          >
            <Text fontSize={15} fontWeight="semibold" color={COLORS.INK}>
              Decline
            </Text>
          </View>
        </View>
      ) : null}
    </View>
  );
};

const describe = (transfer: Transfer) => {
  const { state, bytes, size, bytesPerSecond, milliseconds } = transfer;
  if (state === "PREPARING") {
    return `Hashing… ${formatBytes(bytes)} of ${formatBytes(size)}`;
  }
  if (state === "OFFERED") {
    return `${formatBytes(size)}, waiting for an answer`;
  }
  if (state === "TRANSFERRING") {
    return `${formatBytes(bytes)} of ${formatBytes(size)} · ${formatBytes(bytesPerSecond)}/s`;
  }
  if (state === "PAUSED") {
    return `Paused at ${formatBytes(bytes)} of ${formatBytes(size)}, waiting for the other phone`;
  }
  if (state === "DONE") {
    return milliseconds === null
      ? `${formatBytes(size)}, done`
      : `${formatBytes(size)} in ${(milliseconds / 1000).toFixed(1)} s · ${formatBytes((size * 1000) / Math.max(milliseconds, 1))}/s`;
  }
  if (state === "DECLINED") {
    return "Declined";
  }
  if (state === "CANCELLED") {
    return "Cancelled";
  }
  if (state === "FAILED") {
    return "Failed";
  }
  return assertUnreachable(state);
};

export default TransferRow;
