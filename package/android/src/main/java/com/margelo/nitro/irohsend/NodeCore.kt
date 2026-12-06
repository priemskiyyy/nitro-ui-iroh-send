package com.margelo.nitro.irohsend

import android.content.Context

/**
 * iroh_send_core's C functions, through the JNI bridge in android/jni. A node is a handle that only these functions
 * read, 0 if it couldn't be created. Strings cross as UTF-8 bytes, which the C functions take and return.
 */
internal object NodeCore {
  /**
   * A node that keeps its key, its store and its transfers in `folder`. The first call also hands Rust `context`, the
   * app's, which iroh reads the network's settings through.
   */
  @JvmStatic external fun create(folder: ByteArray, listener: NodeListener, context: Context): Long

  @JvmStatic external fun destroy(node: Long)

  @JvmStatic external fun id(node: Long): ByteArray

  @JvmStatic external fun port(node: Long): Int

  @JvmStatic external fun addresses(node: Long): ByteArray

  @JvmStatic external fun addPeer(node: Long, id: ByteArray, addresses: ByteArray): Boolean

  @JvmStatic external fun networkChanged(node: Long)

  @JvmStatic
  external fun send(
    node: Long,
    peer: ByteArray,
    peerName: ByteArray,
    path: ByteArray,
    mimeType: ByteArray,
    sender: ByteArray,
  ): ByteArray

  @JvmStatic external fun accept(node: Long, id: ByteArray): Boolean

  @JvmStatic external fun decline(node: Long, id: ByteArray): Boolean

  @JvmStatic external fun cancel(node: Long, id: ByteArray): Boolean

  @JvmStatic external fun forget(node: Long, id: ByteArray): Boolean

  @JvmStatic external fun transfers(node: Long): ByteArray
}
