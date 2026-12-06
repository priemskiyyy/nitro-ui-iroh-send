package com.margelo.nitro.irohsend

import android.content.ContentResolver
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.Executor

/**
 * The system's pickers: the photo picker, for one video, and the file picker, for one file of any kind. Neither needs
 * a storage permission, since the user grants the app the one file picked. What's picked is copied into the node's
 * folder a megabyte at a time, never held in memory, since the node needs a file of its own to hash and send.
 */
internal object FilePicker {
  private const val BUFFER_SIZE = 1024 * 1024

  /** Shows the picker for `kind`, and calls `onPicked` with the copy in `folder`, or nil if nothing was picked. */
  fun pick(
    activity: ComponentActivity,
    kind: PickKind,
    folder: File,
    io: Executor,
    onPicked: (Result<PickedFile?>) -> Unit,
  ) {
    // The registry is the one an activity's pickers report to; registering here rather than when the activity starts
    // means a picker open while Android recreates the activity loses its answer, which the portrait-only demo avoids.
    val key = "nitro-ui-iroh-send.pick.${System.nanoTime()}"
    val copy = { uri: Uri? ->
      if (uri == null) {
        onPicked(Result.success(null))
      } else {
        io.execute { onPicked(runCatching { copyIn(activity.contentResolver, uri, folder) }) }
      }
    }
    if (kind == PickKind.VIDEO) {
      lateinit var launcher: ActivityResultLauncher<PickVisualMediaRequest>
      launcher =
        activity.activityResultRegistry.register(key, ActivityResultContracts.PickVisualMedia()) { uri ->
          launcher.unregister()
          copy(uri)
        }
      launcher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.VideoOnly))
      return
    }
    if (kind == PickKind.FILE) {
      lateinit var launcher: ActivityResultLauncher<Array<String>>
      launcher =
        activity.activityResultRegistry.register(key, ActivityResultContracts.OpenDocument()) { uri ->
          launcher.unregister()
          copy(uri)
        }
      launcher.launch(arrayOf("*/*"))
      return
    }
    throw IllegalArgumentException("There's no picker for $kind.")
  }

  private fun copyIn(resolver: ContentResolver, uri: Uri, folder: File): PickedFile {
    val target = File(folder, safeName(displayName(resolver, uri)))
    val input = resolver.openInputStream(uri) ?: throw IOException("The file picked can't be read.")
    input.use { source -> FileOutputStream(target).use { source.copyTo(it, BUFFER_SIZE) } }
    return PickedFile(target.path, resolver.getType(uri) ?: "application/octet-stream")
  }

  private fun displayName(resolver: ContentResolver, uri: Uri): String? =
    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
      if (cursor.moveToFirst()) cursor.getString(0) else null
    }

  /** The picked file's name as a plain file name: no folders, no hidden files. */
  private fun safeName(name: String?): String {
    val last = name?.substringAfterLast('/')?.filterNot(Char::isISOControl).orEmpty()
    if (last.isEmpty() || last.startsWith('.')) return "file$last"
    return last
  }
}
