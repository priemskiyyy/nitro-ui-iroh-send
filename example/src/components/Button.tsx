import type React from "react";
import { Text, View } from "nitro-ui-renderer";

import { useColors } from "hooks/useColors";
import { useTapGesture } from "hooks/useTapGesture";
import type { Palette } from "types/Palette";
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
  const colors = useColors();
  const tap = useTapGesture(onTap);
  const { background, text } = colorsOf(tone, colors);

  return (
    <View
      layout={{
        flex: 1,
        alignItems: "center",
        paddingVertical: 11,
        paddingHorizontal: 12,
      }}
      style={{ background, cornerRadius: 12 }}
      gestureRecognizers={tap}
    >
      <Text fontSize={15} fontWeight="semibold" color={text}>
        {label}
      </Text>
    </View>
  );
};

const colorsOf = (tone: Tone, colors: Palette) => {
  if (tone === "PRIMARY") {
    return { background: colors.ACCENT, text: colors.WHITE };
  }
  if (tone === "PLAIN") {
    return { background: colors.LINE, text: colors.INK };
  }
  return assertUnreachable(tone);
};

export default Button;
