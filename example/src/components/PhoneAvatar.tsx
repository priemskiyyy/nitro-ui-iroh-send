import type React from "react";
import type { Phone } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import { useColors } from "hooks/useColors";
import { useTapGesture } from "hooks/useTapGesture";
import { avatarColorOf } from "utils/avatarColorOf";
import { initialOf } from "utils/initialOf";

type PhoneAvatarProps = {
  phone: Phone;
  /** Ringed when tapping it sends something. */
  isReady: boolean;
  onTap: (phone: Phone) => void;
};

/** A phone nearby, as AirDrop shows one: a circle with its initial, and its name under it. */
const PhoneAvatar: React.FunctionComponent<PhoneAvatarProps> = ({
  phone,
  isReady,
  onTap,
}) => {
  const colors = useColors();
  const tap = useTapGesture(() => {
    onTap(phone);
  });
  const name = phone.name === "" ? "A phone" : phone.name;

  return (
    <View
      layout={{ width: 96, alignItems: "center", gap: 6 }}
      gestureRecognizers={tap}
    >
      <View
        layout={{
          width: 68,
          height: 68,
          alignItems: "center",
          justifyContent: "center",
          borderWidth: 3,
        }}
        style={{
          background: avatarColorOf(phone.id),
          cornerRadius: 34,
          borderColor: isReady ? colors.ACCENT : colors.BACKGROUND,
        }}
      >
        <Text fontSize={28} fontWeight="semibold" color={colors.WHITE}>
          {initialOf(name)}
        </Text>
      </View>
      <Text
        fontSize={13}
        fontWeight="medium"
        color={colors.INK}
        textAlign="center"
        numberOfLines={2}
      >
        {name}
      </Text>
    </View>
  );
};

export default PhoneAvatar;
