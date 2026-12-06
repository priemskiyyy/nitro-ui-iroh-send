package com.margelo.nitro.irohsend

import android.content.Context
import android.os.Build
import android.provider.Settings
import com.margelo.nitro.core.Callback
import com.margelo.nitro.renderer.AndroidHost

/** Opens this phone's node. NitroUI calls it on the main thread, where JavaScript calls modules and views live. */
class HybridIrohSend : HybridIrohSendSpec() {
  companion object : HybridIrohSendSpec.Companion {
    private const val PREFERENCES = "IrohSend"
    private const val NAME_KEY = "deviceName"

    override fun open(
      name: String,
      folderName: String,
      onChange: Callback<(change: Change) -> Unit>,
    ): HybridNativeNodeSpec {
      checkMainThread()
      return HybridNativeNode(name, folderName, onChange)
    }

    override fun getDeviceName(): String {
      checkMainThread()
      val context = AndroidHost.activity.applicationContext
      return preferences(context).getString(NAME_KEY, null)
        ?: Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)
        ?: Build.MODEL
    }

    override fun setDeviceName(name: String) {
      checkMainThread()
      preferences(AndroidHost.activity.applicationContext).edit().putString(NAME_KEY, name).apply()
    }

    private fun preferences(context: Context) = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
  }
}
