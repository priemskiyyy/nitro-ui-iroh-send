import { Android, type HybridObject, iOS } from "nitro-core";

import type { Change } from "./Change";
import type { NativeNode } from "./NativeNode.nitro";

/** Sends files to phones nearby, peer to peer, with no server and no account. */
@iOS({ language: "swift", implementation: { className: "HybridIrohSend" } })
@Android({
  language: "kotlin",
  implementation: { className: "HybridIrohSend" },
})
export declare class IrohSend extends HybridObject {
  /**
   * Opens this phone's node, advertised to phones nearby under `name`, and picks up the transfers it was in the middle
   * of when the app was last killed. Use `createIrohSend`, which wraps this in typed, checked values. Phones find each
   * other through the system's own service discovery, Bonjour on iOS and network service discovery on Android, and
   * connect directly over iroh, with no relay and no server. `onChange` is called on the JavaScript thread when the
   * phones nearby or the transfers change, the transfers' progress a few times a second.
   */
  static open(name: string, onChange: (change: Change) => void): NativeNode;

  /**
   * The name the phone's user gave it, where the system lets apps read it: Android's device name. iOS 16 and later
   * say only "iPhone" without an entitlement Apple grants on request, so an app there asks its user for a name.
   */
  static getDeviceName(): string;
}

export * from "#nitro/IrohSend";
