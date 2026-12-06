import type React from "react";
import { useState } from "react";
import { Keyboard, Text, TextInput, View } from "nitro-ui-renderer";

import Button from "components/Button";
import { useColors } from "hooks/useColors";
import { useTapGesture } from "hooks/useTapGesture";

/** Bonjour's TXT record leaves room for this much of a name, and more wouldn't fit a phone's circle anyway. */
const MAX_NAME_LENGTH = 40;

type NameEditorProps = {
  name: string;
  onRename: (name: string) => void;
};

/** The name other phones see this one by, which iOS doesn't tell apps, so its user types it once. */
const NameEditor: React.FunctionComponent<NameEditorProps> = ({
  name,
  onRename,
}) => {
  const colors = useColors();
  const [isEditing, setIsEditing] = useState(false);
  const [draft, setDraft] = useState(name);
  const edit = useTapGesture(() => {
    setDraft(name);
    setIsEditing(true);
  });

  const save = () => {
    const trimmed = draft.trim().slice(0, MAX_NAME_LENGTH);
    if (trimmed !== "") {
      onRename(trimmed);
    }
    setIsEditing(false);
    Keyboard.dismiss().catch(() => undefined);
  };

  return isEditing ? (
    <View layout={{ flexDirection: "row", gap: 10, alignItems: "center" }}>
      <TextInput
        layout={{ flex: 3, paddingHorizontal: 12, paddingVertical: 10 }}
        style={{ background: colors.CARD, cornerRadius: 10 }}
        defaultValue={name}
        placeholder="This phone's name"
        onTextChanged={(change) => {
          setDraft(change.text);
        }}
      />
      <Button label="Done" tone="PRIMARY" onTap={save} />
    </View>
  ) : (
    <View layout={{ flexDirection: "row", gap: 6 }} gestureRecognizers={edit}>
      <Text fontSize={15} color={colors.INK_SOFT}>
        Others see you as
      </Text>
      <Text fontSize={15} fontWeight="semibold" color={colors.ACCENT}>
        {name} ✎
      </Text>
    </View>
  );
};

export default NameEditor;
