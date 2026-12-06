package com.margelo.nitro.irohsend

/**
 * The DNS-SD service phones advertise and browse for, as on iOS, and the keys of its TXT record: the phone's name, its
 * endpoint id and its addresses, so a phone that has it needs nothing else to show it and dial it.
 */
internal object BonjourService {
  const val TYPE = "_irohsend._udp"
  const val NAME_KEY = "name"
  const val ID_KEY = "id"
  const val ADDRESSES_KEY = "addrs"

  /** The most of a phone's name a TXT record carries, in bytes, with the id and the addresses in the same packet. */
  const val MAX_NAME_BYTES = 63
}
