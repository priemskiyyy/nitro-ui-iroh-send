import type React from "react";
import { useEffect, useState } from "react";
import {
  IrohSend,
  type Phone,
  type PickedFile,
  type PickKind,
  useObserved,
} from "nitro-ui-iroh-send";
import {
  ScrollView,
  ScrollViewContent,
  Text,
  useSafeAreaInsets,
  View,
} from "nitro-ui-renderer";

import NameEditor from "components/NameEditor";
import PhoneAvatar from "components/PhoneAvatar";
import SectionTitle from "components/SectionTitle";
import SendChooser from "components/SendChooser";
import TransferRow from "components/TransferRow";
import { NODE } from "constants/NODE";
import { TEST_FILE_MEGABYTES } from "constants/TEST_FILE_MEGABYTES";
import { useAutoSave } from "hooks/useAutoSave";
import { useColors } from "hooks/useColors";

const App: React.FunctionComponent = () => {
  const colors = useColors();
  const insets = useSafeAreaInsets();
  const phones = useObserved(NODE.phones);
  const transfers = useObserved(NODE.transfers);
  const saves = useAutoSave(transfers);
  const [name, setName] = useState(() => IrohSend.getDeviceName());
  const [picked, setPicked] = useState<PickedFile | undefined>(undefined);

  useEffect(() => {
    NODE.open(IrohSend.getDeviceName());
    return NODE.close;
  }, []);

  const rename = (next: string) => {
    IrohSend.setDeviceName(next);
    NODE.setName(next);
    setName(next);
  };

  const pick = (kind: PickKind) => {
    NODE.pick(kind).then(
      (file) => {
        if (file !== undefined) {
          setPicked(file);
        }
      },
      () => undefined
    );
  };

  const writeTestFile = () => {
    NODE.writeTestFile(TEST_FILE_MEGABYTES).then(setPicked, () => undefined);
  };

  // Each pick is sent once: the node takes the file over, and deletes it when the transfer ends.
  const sendTo = (phone: Phone) => {
    if (picked === undefined) {
      return;
    }
    NODE.send(phone, picked);
    setPicked(undefined);
  };

  return (
    <View
      layout={{ flex: 1, paddingTop: insets.top + 8, paddingHorizontal: 16 }}
      style={{ background: colors.BACKGROUND }}
    >
      <ScrollView layout={{ flex: 1 }}>
        <ScrollViewContent
          layout={{ gap: 14, paddingBottom: insets.bottom + 16 }}
        >
          <Text fontSize={32} fontWeight="bold" color={colors.INK}>
            Send
          </Text>
          <NameEditor name={name} onRename={rename} />
          <SectionTitle title="WHAT TO SEND" />
          <SendChooser
            picked={picked}
            onPick={pick}
            onTestFile={writeTestFile}
            onClear={() => {
              setPicked(undefined);
            }}
          />
          <SectionTitle title="NEARBY" />
          {phones.length === 0 ? (
            <Text fontSize={15} color={colors.INK_SOFT}>
              Looking for phones with this app open, on the same Wi-Fi or
              hotspot…
            </Text>
          ) : null}
          <View layout={{ flexDirection: "row", flexWrap: "wrap", gap: 8 }}>
            {phones.map((phone) => (
              <PhoneAvatar
                key={phone.id}
                phone={phone}
                isReady={picked !== undefined}
                onTap={sendTo}
              />
            ))}
          </View>
          {transfers.length > 0 ? <SectionTitle title="TRANSFERS" /> : null}
          {transfers.map((transfer) => (
            <TransferRow
              key={transfer.id}
              transfer={transfer}
              save={saves[transfer.id]}
            />
          ))}
        </ScrollViewContent>
      </ScrollView>
    </View>
  );
};

export default App;
