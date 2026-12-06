import { Android, type HybridObject, iOS } from "nitro-core";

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
   * Offers the file at `path` to the phone `peer`, as `mimeType`, once it's hashed. The node takes the file over and
   * deletes it once the transfer ends, so pass a copy of the app's own, as `pickVideo` and `pickFile` make. Returns
   * the transfer's id, or an empty string if the peer's id or the path doesn't parse.
   */
  send(peer: string, path: string, mimeType: string): string;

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
   * Writes a file of `megabytes` megabytes that don't repeat, for sending in tests and measurements, and returns its
   * path, in a folder the node owns.
   */
  writeTestFile(megabytes: number): Promise<string>;

  /** Stops advertising and closes every connection. Transfers under way pick up when the app opens the node again. */
  close(): void;
}

export * from "#nitro/NativeNode";
