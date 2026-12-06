import { assertUnreachable } from "./assertUnreachable";
import type { Change } from "./Change";
import { createObservable } from "./createObservable";
import { IrohSend } from "./IrohSend.nitro";
import type { NativeNode } from "./NativeNode.nitro";
import { parseJson } from "./parseJson";
import type { Phone } from "./Phone";
import { PHONES, TRANSFERS } from "./schemas";
import type { Transfer } from "./Transfer";

/**
 * This phone's side of sending files to phones nearby, peer to peer. It's created apart from opening, so its values
 * can be passed around and rendered before any phone is found, and nothing asks for the network until `open`.
 *
 * @example
 * ```ts
 * const send = createIrohSend();
 * send.open("Zhenya's iPhone");
 * const phones = useObserved(send.phones);
 * send.send(phones[0].id, path, "video/quicktime");
 * ```
 */
export const createIrohSend = () => {
  let native: NativeNode | null = null;
  const phones = createObservable<Phone[]>([]);
  const transfers = createObservable<Transfer[]>([]);

  const getNative = () => {
    if (native === null) {
      throw new Error("Open the node before sending.");
    }
    return native;
  };

  const pullPhones = (opened: NativeNode) => {
    const pulled = parseJson(opened.getNearby(), PHONES);
    if (pulled !== undefined) {
      phones.set(pulled);
    }
  };

  const pullTransfers = (opened: NativeNode) => {
    const pulled = parseJson(opened.getTransfers(), TRANSFERS);
    if (pulled !== undefined) {
      transfers.set(pulled);
    }
  };

  const open = (name: string) => {
    if (native !== null) {
      return;
    }
    const opened = IrohSend.open(name, (change: Change) => {
      // A change can still be on its way to this thread when the node closes.
      if (native !== opened) {
        return;
      }
      if (change === "NEARBY") {
        pullPhones(opened);
        return;
      }
      if (change === "TRANSFERS") {
        pullTransfers(opened);
        return;
      }
      assertUnreachable(change);
    });
    native = opened;
    pullPhones(opened);
    pullTransfers(opened);
  };

  const close = () => {
    if (native === null) {
      return;
    }
    native.close();
    native = null;
    phones.set([]);
  };

  return {
    /** The phones nearby, never this one. */
    phones: phones.observable,
    /** Every transfer, the newest first. */
    transfers: transfers.observable,
    /** Opens the node under `name`, and picks up the transfers it was in the middle of. */
    open,
    /** Stops advertising and closes every connection. Transfers under way pick up on the next `open`. */
    close,
    /** This phone's endpoint id. */
    getId: () => getNative().getId(),
    /** The name other phones see this one by. */
    setName: (name: string) => {
      getNative().setName(name);
    },
    /**
     * Offers the file at `path` to the phone `peer`, and returns the transfer's id. The node takes the file over and
     * deletes it once the transfer ends.
     */
    send: (peer: string, path: string, mimeType: string) =>
      getNative().send(peer, path, mimeType),
    accept: (id: string) => getNative().accept(id),
    decline: (id: string) => getNative().decline(id),
    cancel: (id: string) => getNative().cancel(id),
    /** Takes a transfer that's over off the list. */
    forget: (id: string) => getNative().forget(id),
    /** Links a phone discovery can't see, such as an emulator, by its id and `ip:port` addresses. */
    addPeer: (id: string, addresses: string) =>
      getNative().addPeer(id, addresses),
    /** Writes a file of `megabytes` that don't repeat, to send in tests and measurements, and returns its path. */
    writeTestFile: (megabytes: number) => getNative().writeTestFile(megabytes),
  };
};

export type IrohSendNode = ReturnType<typeof createIrohSend>;
