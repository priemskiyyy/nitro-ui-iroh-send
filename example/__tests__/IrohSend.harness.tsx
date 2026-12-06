import { afterEach, describe, expect, it, waitFor } from "nitro-ui-harness";
import {
  createIrohSend,
  type Direction,
  type IrohSendNode,
} from "nitro-ui-iroh-send";

import { TEST_FILE_MEGABYTES } from "constants/TEST_FILE_MEGABYTES";

// The nodes a test opens find each other through service discovery and send over iroh, as two phones would, from
// folders of their own in this app.

/** How long two nodes take to find each other, at most, in milliseconds: an emulator's discovery can take half a minute. */
const FIND_TIMEOUT = 45_000;

/** How long a test file takes to cross, at most, in milliseconds. */
const TRANSFER_TIMEOUT = 30_000;

/** How long a test that finds a node and sends it a file may take, in milliseconds. */
const SENDING_TEST_TIMEOUT = 120_000;

const MEBIBYTE = 1024 * 1024;

/** Sets this run's folders apart from the ones earlier runs left, and from the demo's. */
const RUN = Date.now().toString(36);

let folderCount = 0;

const freshFolder = () => {
  folderCount += 1;
  return `test-${RUN}-${folderCount.toString()}`;
};

/** The nodes a test opened, closed after it, even if it failed. */
let opened: IrohSendNode[] = [];

afterEach(() => {
  for (const node of opened) {
    node.close();
  }
  opened = [];
});

/** Opens a node under `name`. Opening a folder again picks up its transfers, as an app opened again does. */
const open = (name: string, folderName = freshFolder()) => {
  const node = createIrohSend({ folderName });
  node.open(name);
  opened.push(node);
  return node;
};

/** Waits until `node` finds `other`, and returns `other` as `node` sees it. */
const find = (node: IrohSendNode, other: IrohSendNode) => {
  const id = other.getId();
  return waitFor(
    () => {
      const phone = node.phones.get().find((nearby) => nearby.id === id);
      if (phone === undefined) {
        throw new Error(`${id} isn't nearby yet.`);
      }
      return phone;
    },
    { timeout: FIND_TIMEOUT }
  );
};

/** `node`'s transfer in `direction`. Each test opens nodes of its own, so there's one at most. */
const transferOf = (node: IrohSendNode, direction: Direction) => {
  const transfer = node.transfers
    .get()
    .find((candidate) => candidate.direction === direction);
  if (transfer === undefined) {
    throw new Error(`There's no ${direction} transfer yet.`);
  }
  return transfer;
};

/** Opens a sender and a receiver that have found each other, and offers the receiver a test file of `megabytes`. */
const offer = async (megabytes: number, receiverFolder = freshFolder()) => {
  const sender = open("Sender");
  const receiver = open("Receiver", receiverFolder);
  const phone = await find(sender, receiver);
  const file = await sender.writeTestFile(megabytes);
  const id = sender.send(phone, file);
  const offered = await waitFor(
    () => {
      const incoming = transferOf(receiver, "INCOMING");
      expect(incoming.state).toBe("OFFERED");
      return incoming;
    },
    { timeout: TRANSFER_TIMEOUT }
  );
  return { sender, receiver, outgoingId: id, offered };
};

describe("createIrohSend", () => {
  it(
    "finds another phone on the same network, under the name it was opened with",
    async () => {
      const first = open("Женя's phone 🌵");
      const second = open("Second 📱");

      const secondAsFirstSeesIt = await find(first, second);
      const firstAsSecondSeesIt = await find(second, first);

      expect(secondAsFirstSeesIt.name).toBe("Second 📱");
      expect(firstAsSecondSeesIt.name).toBe("Женя's phone 🌵");
    },
    SENDING_TEST_TIMEOUT
  );

  it(
    "sends a file whole to a phone that accepts it, which saves it where it keeps files",
    async () => {
      const { sender, receiver, offered } = await offer(1);

      expect(offered.peerName).toBe("Sender");
      expect(offered.size).toBe(MEBIBYTE);
      receiver.accept(offered.id);

      const received = await waitFor(
        () => {
          const incoming = transferOf(receiver, "INCOMING");
          expect(incoming.state).toBe("DONE");
          expect(transferOf(sender, "OUTGOING").state).toBe("DONE");
          return incoming;
        },
        { timeout: TRANSFER_TIMEOUT }
      );
      expect(received.bytes).toBe(MEBIBYTE);
      expect(received.drops).toBe(0);
      expect(["FILES", "DOWNLOADS"]).toContain(await receiver.save(received));
    },
    SENDING_TEST_TIMEOUT
  );

  it(
    "tells the sender when the other phone declines",
    async () => {
      const { sender, receiver, offered } = await offer(1);

      receiver.decline(offered.id);

      await waitFor(
        () => {
          expect(transferOf(sender, "OUTGOING").state).toBe("DECLINED");
        },
        { timeout: TRANSFER_TIMEOUT }
      );
    },
    SENDING_TEST_TIMEOUT
  );

  it(
    "takes an offer back from the other phone when the sender cancels it before it's answered",
    async () => {
      const { sender, receiver, outgoingId } = await offer(1);

      sender.cancel(outgoingId);

      await waitFor(
        () => {
          expect(transferOf(receiver, "INCOMING").state).toBe("CANCELLED");
        },
        { timeout: TRANSFER_TIMEOUT }
      );
    },
    SENDING_TEST_TIMEOUT
  );

  it(
    "ends a transfer on both phones when the sender cancels it under way",
    async () => {
      const { sender, receiver, outgoingId, offered } =
        await offer(TEST_FILE_MEGABYTES);
      receiver.accept(offered.id);
      // As soon as the sender hears of it: two nodes in one emulator move the whole file in well under a second.
      await waitFor(
        () => {
          expect(transferOf(sender, "OUTGOING").state).toBe("TRANSFERRING");
        },
        { timeout: TRANSFER_TIMEOUT, interval: 5 }
      );

      sender.cancel(outgoingId);

      await waitFor(
        () => {
          expect(transferOf(receiver, "INCOMING").state).toBe("CANCELLED");
          expect(transferOf(sender, "OUTGOING").state).toBe("CANCELLED");
        },
        { timeout: TRANSFER_TIMEOUT }
      );
    },
    SENDING_TEST_TIMEOUT
  );

  it(
    "finishes a transfer it accepted when the receiving app opens again",
    async () => {
      const receiverFolder = freshFolder();
      const {
        sender,
        receiver: closing,
        offered,
      } = await offer(TEST_FILE_MEGABYTES, receiverFolder);

      // Closed as it accepts, since two nodes in one emulator move the whole file before a test sees the first byte.
      // That a partial file is kept and only the rest fetched, the Rust tests check.
      closing.accept(offered.id);
      closing.close();
      const reopened = open("Receiver", receiverFolder);

      const received = await waitFor(
        () => {
          const incoming = transferOf(reopened, "INCOMING");
          expect(incoming.state).toBe("DONE");
          expect(transferOf(sender, "OUTGOING").state).toBe("DONE");
          return incoming;
        },
        { timeout: FIND_TIMEOUT + TRANSFER_TIMEOUT }
      );
      expect(received.bytes).toBe(TEST_FILE_MEGABYTES * MEBIBYTE);
      expect(received.drops).toBe(1);
    },
    SENDING_TEST_TIMEOUT
  );
});
