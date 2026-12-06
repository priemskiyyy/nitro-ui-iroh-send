package com.margelo.nitro.irohsend

import android.os.Looper

/** Stops a call made off the main thread, where NitroUI calls modules and the node is used. */
internal fun checkMainThread() {
  check(Looper.myLooper() == Looper.getMainLooper()) { "IrohSend is used only on the main thread." }
}
