import { Android, type HybridObject, iOS } from "nitro-core";

import type { PickKind } from "./PickKind";
import type { SaveDestination } from "./SaveDestination";

/**
 * The native side of `createIrohSend`: a Rust node with an iroh endpoint and an iroh-blobs store on disk, advertised
 * and found through the system's service discovery. This is the untyped layer: phones and transfers cross as JSON,
 * which `createIrohSend` checks.
 */
@iOS({ language: "swift", implementation: { className: "HybridNativeNode" } })
@Android({
  language: "kotlin",
  implementation: { className: "HybridNativeNode" },
})
export declare class NativeNode extends HybridObject {
  /** This phone's iroh endpoint id: the public key other phones dial it by, the same every time the app opens. */
  getId(): string;

  /** The phones nearby, as discovery found them, as JSON: `[{ id, name }]`, never this phone itself. */
  getNearby(): string;

  /**
   * Every transfer, the newest first, as JSON: `[{ id, direction, peer, name, size, mimeType, sender, state, bytes,
   * bytesPerSecond, path, milliseconds }]`. `onChange` isn't called for the transfers again until this is.
   */
  getTransfers(): string;

  /** The name other phones see this one by. */
  setName(name: string): void;

  /**
   * Offers the file at `path` to the phone `peer`, named `peerName`, as `mimeType`, once it's hashed. The node takes
   * the file over and deletes it once the transfer ends, so pass a copy of the app's own, as `pick` makes. Returns the
   * transfer's id, or an empty string if the peer's id or the path doesn't parse.
   */
  send(peer: string, peerName: string, path: string, mimeType: string): string;

  /**
   * Shows the system's picker, Photos' for videos or the file picker, and copies the file picked into a folder of the
   * node's, streaming it, never holding it in memory. Resolves with `{ path, mimeType }` as JSON, or an empty string
   * if nothing was picked.
   */
  pick(kind: PickKind): Promise<string>;

  /**
   * Moves the received file at `path` out of the node's folder to where the phone keeps such files: a video or a
   * photo into Photos on iOS, and into Movies or Pictures on Android, anything else into Files on iOS and Downloads
   * on Android. iOS asks for permission to add to Photos the first time; Android 9 and older, which need a storage
   * permission for this, aren't supported. Rejects if the file can't be saved, and then leaves it where it is.
   */
  save(path: string, mimeType: string): Promise<SaveDestination>;

  /**
   * Keeps the screen on while `isAwake`, since iOS suspends an app soon after the screen locks or the app leaves it,
   * and Android may freeze it. On iOS, the app also asks for the half minute or so of background time it's given, so
   * a transfer goes on for a while after the user switches apps.
   */
  setKeepAwake(isAwake: boolean): void;

  /** Accepts an offer. Returns false if `id` isn't an offer waiting for an answer. */
  accept(id: string): boolean;

  /** Declines an offer. Returns false if `id` isn't an offer waiting for an answer. */
  decline(id: string): boolean;

  /** Stops a transfer and tells the other phone. Returns false if it's over already. */
  cancel(id: string): boolean;

  /** Takes a transfer that's over off the list, deleting what it received unless it was saved elsewhere. */
  forget(id: string): boolean;

  /**
   * Tells the node where a phone that discovery can't see is, such as an emulator behind a network of its own: `id`
   * is its endpoint id and `addresses` its `ip:port` pairs, separated by commas. Returns false if either doesn't
   * parse.
   */
  addPeer(id: string, addresses: string): boolean;

  /**
   * Writes a file of `megabytes` megabytes that don't repeat, nor match any other test file's, for sending in tests
   * and measurements, and returns its path, in a folder the node owns.
   */
  writeTestFile(megabytes: number): Promise<string>;

  /** Stops advertising and closes every connection. Transfers under way pick up when the app opens the node again. */
  close(): void;
}

export * from "#nitro/NativeNode";
