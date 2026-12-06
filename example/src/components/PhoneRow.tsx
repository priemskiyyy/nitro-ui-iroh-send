import type React from "react";
import type { Phone } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";

type PhoneRowProps = {
  phone: Phone;
  onTap: (phone: Phone) => void;
};

const PhoneRow: React.FunctionComponent<PhoneRowProps> = ({ phone, onTap }) => {
  const tap = useTapGesture(() => {
    onTap(phone);
  });

  return (
    <View
      layout={{
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        padding: 14,
      }}
      style={{ background: COLORS.CARD, cornerRadius: 14 }}
      gestureRecognizers={tap}
    >
      <View
        layout={{
          width: 40,
          height: 40,
          alignItems: "center",
          justifyContent: "center",
        }}
        style={{ background: COLORS.ACCENT_SOFT, cornerRadius: 20 }}
      >
        <Text fontSize={18}>📱</Text>
      </View>
      <View layout={{ flex: 1, gap: 2 }}>
        <Text fontSize={17} fontWeight="semibold" color={COLORS.INK}>
          {phone.name === "" ? "A phone" : phone.name}
        </Text>
        <Text fontSize={12} color={COLORS.INK_SOFT}>
          {phone.id.slice(0, 10)}
        </Text>
      </View>
    </View>
  );
};

export default PhoneRow;
