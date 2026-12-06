import type React from "react";
import type { PickedFile, PickKind } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import Button from "components/Button";
import { TEST_FILE_MEGABYTES } from "constants/TEST_FILE_MEGABYTES";
import { useColors } from "hooks/useColors";
import { useTapGesture } from "hooks/useTapGesture";
import { fileName } from "utils/fileName";

type SendChooserProps = {
  picked: PickedFile | undefined;
  onPick: (kind: PickKind) => void;
  onTestFile: () => void;
  onClear: () => void;
};

/** What to send: a video from Photos, any file, or a test file, and then what's picked, until it's sent. */
const SendChooser: React.FunctionComponent<SendChooserProps> = ({
  picked,
  onPick,
  onTestFile,
  onClear,
}) => {
  const colors = useColors();
  const clear = useTapGesture(onClear);

  return picked === undefined ? (
    <View layout={{ flexDirection: "row", gap: 10 }}>
      <Button
        label="Video"
        tone="PRIMARY"
        onTap={() => {
          onPick("VIDEO");
        }}
      />
      <Button
        label="File"
        tone="PRIMARY"
        onTap={() => {
          onPick("FILE");
        }}
      />
      <Button
        label={`${TEST_FILE_MEGABYTES.toString()} MB test`}
        tone="PLAIN"
        onTap={onTestFile}
      />
    </View>
  ) : (
    <View
      layout={{
        flexDirection: "row",
        alignItems: "center",
        gap: 12,
        padding: 14,
      }}
      style={{ background: colors.ACCENT_SOFT, cornerRadius: 14 }}
    >
      <View layout={{ flex: 1, gap: 2 }}>
        <Text
          fontSize={16}
          fontWeight="semibold"
          color={colors.INK}
          numberOfLines={1}
        >
          {fileName(picked.path)}
        </Text>
        <Text fontSize={13} color={colors.INK_SOFT}>
          Tap a phone to send it
        </Text>
      </View>
      {/* A fixed box the glyph stretches across: measured on its own, Android gives it a hair less than it draws and ellipsizes it. */}
      <View
        layout={{ width: 36, height: 36, justifyContent: "center" }}
        gestureRecognizers={clear}
      >
        <Text fontSize={24} textAlign="center" color={colors.INK_SOFT}>
          ×
        </Text>
      </View>
    </View>
  );
};

export default SendChooser;
