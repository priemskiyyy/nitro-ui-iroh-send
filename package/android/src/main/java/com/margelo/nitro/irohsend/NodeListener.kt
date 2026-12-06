package com.margelo.nitro.irohsend

import androidx.annotation.Keep

/** Hears a Rust node's events, on the node's own threads, and hands them to `onEvent`. */
@Keep
internal class NodeListener(private val onEvent: (event: Int) -> Unit) {
  /** The JNI bridge calls this by its name, which minification keeps. */
  @Keep
  fun hear(event: Int) {
    onEvent(event)
  }

  /** The events, as iroh_send_core.h numbers them. */
  companion object {
    const val TRANSFERS = 0
    const val ADDRESSES = 1
  }
}
