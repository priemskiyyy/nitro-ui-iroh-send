package com.margelo.nitro.irohsend

import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo

/**
 * Advertises the node with Android's network service discovery, which speaks Bonjour, so iPhones find it as Android
 * phones do. The system's mDNS daemon does the multicast, so the app needs no multicast lock.
 */
internal class ServiceAdvertiser(private val nsd: NsdManager) {
  private var registration: NsdManager.RegistrationListener? = null

  /**
   * Advertises the node, replacing what was advertised before. The service is named after the start of the id, which
   * Android renames should another phone have taken it; the phone's name goes in the TXT record, where any name fits.
   */
  fun advertise(name: String, id: String, port: Int, addresses: String) {
    stop()
    val info = NsdServiceInfo()
    info.serviceName = id.take(16)
    info.serviceType = BonjourService.TYPE
    info.port = port
    info.setAttribute(BonjourService.NAME_KEY, name.truncatedToBytes(BonjourService.MAX_NAME_BYTES))
    info.setAttribute(BonjourService.ID_KEY, id)
    info.setAttribute(BonjourService.ADDRESSES_KEY, addresses)
    val listener =
      object : NsdManager.RegistrationListener {
        override fun onServiceRegistered(info: NsdServiceInfo) = Unit

        override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit

        override fun onServiceUnregistered(info: NsdServiceInfo) = Unit

        override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
      }
    registration = listener
    nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
  }

  fun stop() {
    val listener = registration ?: return
    registration = null
    try {
      nsd.unregisterService(listener)
    } catch (error: IllegalArgumentException) {
      // A registration that failed is already gone, and Android says so this way.
    }
  }

  /** The string, cut at a character so that it takes at most `limit` bytes of UTF-8. */
  private fun String.truncatedToBytes(limit: Int): String {
    val result = StringBuilder()
    var bytes = 0
    var index = 0
    while (index < length) {
      val codePoint = codePointAt(index)
      val size = String(Character.toChars(codePoint)).toByteArray(Charsets.UTF_8).size
      if (bytes + size > limit) break
      result.appendCodePoint(codePoint)
      bytes += size
      index += Character.charCount(codePoint)
    }
    return result.toString()
  }
}
