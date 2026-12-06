import type React from "react";
import { Text, View } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";
import { useTapGesture } from "hooks/useTapGesture";
import { assertUnreachable } from "utils/assertUnreachable";

type Tone = "PRIMARY" | "PLAIN";

type ButtonProps = {
  label: string;
  tone: Tone;
  onTap: () => void;
};

const Button: React.FunctionComponent<ButtonProps> = ({
  label,
  tone,
  onTap,
}) => {
  const tap = useTapGesture(onTap);
  const colors = colorsOf(tone);

  return (
    <View
      layout={{
        flex: 1,
        alignItems: "center",
        paddingVertical: 11,
        paddingHorizontal: 12,
      }}
      style={{ background: colors.background, cornerRadius: 12 }}
      gestureRecognizers={tap}
    >
      <Text fontSize={15} fontWeight="semibold" color={colors.text}>
        {label}
      </Text>
    </View>
  );
};

const colorsOf = (tone: Tone) => {
  if (tone === "PRIMARY") {
    return { background: COLORS.ACCENT, text: COLORS.WHITE };
  }
  if (tone === "PLAIN") {
    return { background: COLORS.LINE, text: COLORS.INK };
  }
  return assertUnreachable(tone);
};

export default Button;
