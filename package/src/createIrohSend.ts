import { assertUnreachable } from "./assertUnreachable";
import type { Change } from "./Change";
import { createObservable } from "./createObservable";
import { IrohSend } from "./IrohSend.nitro";
import type { NativeNode } from "./NativeNode.nitro";
import { parseJson } from "./parseJson";
import type { Phone } from "./Phone";
import type { PickedFile } from "./PickedFile";
import type { PickKind } from "./PickKind";
import type { SaveDestination } from "./SaveDestination";
import { PHONES, PICKED_FILE, TRANSFERS } from "./schemas";
import type { Transfer, TransferState } from "./Transfer";

type IrohSendOptions = {
  /** The folder of the app's the node keeps its key, store and transfers in. Tests open nodes in folders of their own. */
  folderName?: string;
};

/** The states in which bytes move or soon will, and the phone has to stay awake for them. */
const IS_BUSY = {
  PREPARING: true,
  OFFERED: true,
  TRANSFERRING: true,
  PAUSED: true,
  DONE: false,
  DECLINED: false,
  CANCELLED: false,
  FAILED: false,
} satisfies Record<TransferState, boolean>;

/**
 * This phone's side of sending files to phones nearby, peer to peer. It's created apart from opening, so its values
 * can be passed around and rendered before any phone is found, and nothing asks for the network until `open`. While
 * a transfer is under way, the screen stays on.
 *
 * @example
 * ```ts
 * const node = createIrohSend();
 * node.open(IrohSend.getDeviceName());
 * const phones = useObserved(node.phones);
 * const video = await node.pick("VIDEO");
 * if (video !== undefined) node.send(phones[0], video);
 * ```
 */
export const createIrohSend = ({
  folderName = "IrohSend",
}: IrohSendOptions = {}) => {
  let native: NativeNode | null = null;
  let isKeepingAwake = false;
  const phones = createObservable<Phone[]>([]);
  const transfers = createObservable<Transfer[]>([]);

  const getNative = () => {
    if (native === null) {
      throw new Error("Open the node first.");
    }
    return native;
  };

  const keepAwake = (opened: NativeNode, isAwake: boolean) => {
    if (isAwake === isKeepingAwake) {
      return;
    }
    isKeepingAwake = isAwake;
    opened.setKeepAwake(isAwake);
  };

  const pullPhones = (opened: NativeNode) => {
    const pulled = parseJson(opened.getNearby(), PHONES);
    if (pulled !== undefined) {
      phones.set(pulled);
    }
  };

  const pullTransfers = (opened: NativeNode) => {
    const pulled = parseJson(opened.getTransfers(), TRANSFERS);
    if (pulled === undefined) {
      return;
    }
    transfers.set(pulled);
    keepAwake(
      opened,
      pulled.some((transfer) => IS_BUSY[transfer.state])
    );
  };

  const open = (name: string) => {
    if (native !== null) {
      return;
    }
    const opened = IrohSend.open(name, folderName, (change: Change) => {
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
    keepAwake(native, false);
    native.close();
    native = null;
    phones.set([]);
  };

  const toPickedFile = (json: string) => {
    if (json === "") {
      return undefined;
    }
    const picked = parseJson(json, PICKED_FILE);
    if (picked === undefined) {
      throw new Error("The picker returned something other than a file.");
    }
    return picked;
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
    /** Shows the system's picker, and resolves with a copy of the file picked, or undefined if none was. */
    pick: async (kind: PickKind): Promise<PickedFile | undefined> =>
      toPickedFile(await getNative().pick(kind)),
    /**
     * Offers `file` to `phone`, and returns the transfer's id. The node takes the file over and deletes it once the
     * transfer ends.
     */
    send: (phone: Phone, file: PickedFile) =>
      getNative().send(phone.id, phone.name, file.path, file.mimeType),
    accept: (id: string) => getNative().accept(id),
    decline: (id: string) => getNative().decline(id),
    cancel: (id: string) => getNative().cancel(id),
    /**
     * Moves a file that arrived out of the node's folder to where the phone keeps such files, and says where. The
     * transfer stays on the list, with nothing left to delete.
     */
    save: async (transfer: Transfer): Promise<SaveDestination> => {
      if (transfer.direction !== "INCOMING" || transfer.path === null) {
        throw new Error("Only a file that arrived whole can be saved.");
      }
      return getNative().save(transfer.path, transfer.mimeType);
    },
    /** Takes a transfer that's over off the list, deleting what it received unless it was saved. */
    forget: (id: string) => getNative().forget(id),
    /** Links a phone discovery can't see, such as an emulator, by its id and `ip:port` addresses. */
    addPeer: (id: string, addresses: string) =>
      getNative().addPeer(id, addresses),
    /** Writes a file of `megabytes` that don't repeat, to send in tests and measurements. */
    writeTestFile: async (megabytes: number): Promise<PickedFile> => ({
      path: await getNative().writeTestFile(megabytes),
      mimeType: "application/octet-stream",
    }),
  };
};

export type IrohSendNode = ReturnType<typeof createIrohSend>;
