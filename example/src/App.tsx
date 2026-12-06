import type React from "react";
import { useEffect, useState } from "react";
import { IrohSend, type Phone, useObserved } from "nitro-ui-iroh-send";
import {
  ScrollView,
  ScrollViewContent,
  Text,
  useSafeAreaInsets,
  View,
} from "nitro-ui-renderer";

import PhoneRow from "components/PhoneRow";
import TransferRow from "components/TransferRow";
import { COLORS } from "constants/COLORS";
import { NODE } from "constants/NODE";

/** The test file the spike sends: big enough to time, small enough for a simulator's disk. */
const TEST_FILE_MEGABYTES = 200;

const App: React.FunctionComponent = () => {
  const insets = useSafeAreaInsets();
  const phones = useObserved(NODE.phones);
  const transfers = useObserved(NODE.transfers);
  const [name] = useState(() => IrohSend.getDeviceName());

  useEffect(() => {
    NODE.open(name);
    return NODE.close;
  }, [name]);

  const sendTestFile = (phone: Phone) => {
    NODE.writeTestFile(TEST_FILE_MEGABYTES).then(
      (path) => {
        NODE.send(phone.id, path, "application/octet-stream");
      },
      () => undefined
    );
  };

  return (
    <View
      layout={{ flex: 1, paddingTop: insets.top + 8, paddingHorizontal: 16 }}
      style={{ background: COLORS.BACKGROUND }}
    >
      <ScrollView layout={{ flex: 1 }}>
        <ScrollViewContent
          layout={{ gap: 12, paddingBottom: insets.bottom + 16 }}
        >
          <Text fontSize={28} fontWeight="bold" color={COLORS.INK}>
            Send
          </Text>
          <Text fontSize={14} color={COLORS.INK_SOFT}>
            You're {name}
          </Text>
          <Text fontSize={13} fontWeight="semibold" color={COLORS.INK_SOFT}>
            NEARBY
          </Text>
          {phones.length === 0 ? (
            <Text fontSize={15} color={COLORS.INK_SOFT}>
              Looking for phones…
            </Text>
          ) : null}
          {phones.map((phone) => (
            <PhoneRow key={phone.id} phone={phone} onTap={sendTestFile} />
          ))}
          {transfers.length > 0 ? (
            <Text fontSize={13} fontWeight="semibold" color={COLORS.INK_SOFT}>
              TRANSFERS
            </Text>
          ) : null}
          {transfers.map((transfer) => (
            <TransferRow key={transfer.id} transfer={transfer} />
          ))}
        </ScrollViewContent>
      </ScrollView>
    </View>
  );
};

export default App;
