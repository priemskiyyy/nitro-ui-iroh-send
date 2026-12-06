import type React from "react";
import type { PickedFile, PickKind } from "nitro-ui-iroh-send";
import { Text, View } from "nitro-ui-renderer";

import Button from "components/Button";
import { COLORS } from "constants/COLORS";
import { TEST_FILE_MEGABYTES } from "constants/TEST_FILE_MEGABYTES";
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
      style={{ background: COLORS.ACCENT_SOFT, cornerRadius: 14 }}
    >
      <View layout={{ flex: 1, gap: 2 }}>
        <Text
          fontSize={16}
          fontWeight="semibold"
          color={COLORS.INK}
          numberOfLines={1}
        >
          {fileName(picked.path)}
        </Text>
        <Text fontSize={13} color={COLORS.INK_SOFT}>
          Tap a phone to send it
        </Text>
      </View>
      <View layout={{ padding: 6 }} gestureRecognizers={clear}>
        <Text fontSize={20} color={COLORS.INK_SOFT}>
          ✕
        </Text>
      </View>
    </View>
  );
};

export default SendChooser;
