package com.margelo.nitro.irohsend

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.annotation.RequiresApi
import java.io.File
import java.io.IOException

/**
 * Moves received files to where an Android phone keeps them, through MediaStore, which needs no permission for files
 * the app adds itself: videos into Movies, photos into Pictures and anything else into Downloads, each in a folder
 * named after the app. MediaStore takes the bytes through a stream, so the file is copied a megabyte at a time and the
 * original deleted.
 */
internal object FileSaver {
  private const val BUFFER_SIZE = 1024 * 1024
  private const val FOLDER = "IrohSend"

  /** Saves `file`, of `mimeType`, and says where it went. Call it off the main thread: it copies the whole file. */
  fun save(context: Context, file: File, mimeType: String): SaveDestination {
    // Before Android 10, MediaStore takes files only with a storage permission this experiment doesn't ask for.
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
      throw IOException("Saving needs Android 10 or later.")
    }
    val place = placeOf(mimeType)
    val resolver = context.contentResolver
    val values =
      ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, file.name)
        put(MediaStore.MediaColumns.MIME_TYPE, mimeType)
        put(MediaStore.MediaColumns.RELATIVE_PATH, "${place.folder}/$FOLDER")
        put(MediaStore.MediaColumns.IS_PENDING, 1)
      }
    val uri = resolver.insert(place.collection, values) ?: throw IOException("MediaStore made no entry for the file.")
    try {
      val output = resolver.openOutputStream(uri) ?: throw IOException("MediaStore's entry can't be written.")
      output.use { target -> file.inputStream().use { it.copyTo(target, BUFFER_SIZE) } }
      // Others see the file only once it's whole.
      values.clear()
      values.put(MediaStore.MediaColumns.IS_PENDING, 0)
      resolver.update(uri, values, null, null)
    } catch (error: IOException) {
      resolver.delete(uri, null, null)
      throw error
    }
    file.delete()
    return place.destination
  }

  private class Place(val collection: Uri, val folder: String, val destination: SaveDestination)

  @RequiresApi(Build.VERSION_CODES.Q)
  private fun placeOf(mimeType: String): Place {
    val volume = MediaStore.VOLUME_EXTERNAL_PRIMARY
    if (mimeType.startsWith("video/")) {
      return Place(MediaStore.Video.Media.getContentUri(volume), Environment.DIRECTORY_MOVIES, SaveDestination.MOVIES)
    }
    if (mimeType.startsWith("image/")) {
      return Place(
        MediaStore.Images.Media.getContentUri(volume),
        Environment.DIRECTORY_PICTURES,
        SaveDestination.PICTURES,
      )
    }
    return Place(MediaStore.Downloads.getContentUri(volume), Environment.DIRECTORY_DOWNLOADS, SaveDestination.DOWNLOADS)
  }
}
