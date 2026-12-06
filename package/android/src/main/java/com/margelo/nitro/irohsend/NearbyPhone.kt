package com.margelo.nitro.irohsend

import org.json.JSONObject

/** A phone discovery found. JavaScript gets its id and its name; the node gets its id and its addresses. */
internal data class NearbyPhone(val id: String, val name: String, val addresses: String) {
  fun toJson(): JSONObject = JSONObject().put("id", id).put("name", name)
}
