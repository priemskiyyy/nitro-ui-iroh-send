package com.margelo.nitro.irohsend

import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.random.Random

/** Files of bytes that don't repeat, for sending in tests and measurements: video compresses nothing away either. */
internal object TestFile {
  private const val MEGABYTE = 1024 * 1024

  /** Writes `megabytes` megabytes to `file`, a megabyte at a time, so the file is never in memory whole. */
  fun write(megabytes: Int, file: File) {
    // A seed of its own, so that no two test files are the same blob: the store would take the second for the first.
    var state = Random.nextLong() or 1L
    val buffer = ByteBuffer.allocate(MEGABYTE).order(ByteOrder.LITTLE_ENDIAN)
    FileOutputStream(file).use { output ->
      repeat(megabytes) {
        buffer.clear()
        while (buffer.hasRemaining()) {
          state = state xor (state shl 13)
          state = state xor (state ushr 7)
          state = state xor (state shl 17)
          buffer.putLong(state)
        }
        output.write(buffer.array())
      }
    }
  }
}
