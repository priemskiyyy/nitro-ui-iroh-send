package com.margelo.nitro.irohsend

import org.json.JSONObject

/** A file copied in from a picker, as JavaScript gets it: where it is, and its type. */
internal data class PickedFile(val path: String, val mimeType: String) {
  fun toJson(): String = JSONObject().put("path", path).put("mimeType", mimeType).toString()
}
