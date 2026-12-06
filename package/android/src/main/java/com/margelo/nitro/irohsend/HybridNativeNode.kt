package com.margelo.nitro.irohsend

import android.net.nsd.NsdManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.WindowManager
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import com.margelo.nitro.core.Callback
import com.margelo.nitro.core.Promise
import com.margelo.nitro.core.callAndForget
import com.margelo.nitro.renderer.AndroidHost
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors
import org.json.JSONArray

/**
 * This phone's node, advertised and found with network service discovery. Everything here runs on the main thread,
 * where NitroUI calls in, so the node is never used from two threads at once and never after it's closed. The node's
 * own threads move the files, and only tell this object about it; copying files in and out runs on a thread of its
 * own.
 */
class HybridNativeNode(
  private var name: String,
  folderName: String,
  private val onChange: Callback<(change: Change) -> Unit>,
) : HybridNativeNodeSpec() {
  private val main = Handler(Looper.getMainLooper())
  private val activity = AndroidHost.activity
  private val context = activity.applicationContext
  private val nsd = context.getSystemService(NsdManager::class.java)
  private val advertiser = ServiceAdvertiser(nsd)
  private var browser: ServiceBrowser? = null
  private var nearby: List<NearbyPhone> = emptyList()
  private val lifecycle = activity.lifecycle

  /** Copies files in from pickers and out to MediaStore, and writes test files, one at a time. */
  private val io = Executors.newSingleThreadExecutor()

  /** The app's own files, kept across launches, so a transfer cut by the app being killed picks up again. */
  private val folder = File(context.filesDir, folderName)

  // Android may freeze the app in the background, and the Wi-Fi may have changed meanwhile, so coming back the node
  // checks its sockets and addresses, and discovery starts over. Added to a started activity, the observer hears
  // ON_START at once, which advertises and browses the first time.
  private val foreground = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_START) wake() }

  /** The Rust node's handle, 0 once closed. Created last, since its threads may call `hear` straight away. */
  private var node = NodeCore.create(folder.path.utf8(), NodeListener(::hear), context)

  init {
    checkMainThread()
    check(node != 0L) { "The node couldn't open its store or a socket on the local network." }
    lifecycle.addObserver(foreground)
  }

  override fun getId(): String = NodeCore.id(openNode()).toString(Charsets.UTF_8)

  override fun getNearby(): String {
    checkMainThread()
    return JSONArray(nearby.map(NearbyPhone::toJson)).toString()
  }

  override fun getTransfers(): String = NodeCore.transfers(openNode()).toString(Charsets.UTF_8)

  override fun setName(name: String) {
    openNode()
    this.name = name
    advertise()
  }

  override fun send(peer: String, peerName: String, path: String, mimeType: String): String =
    NodeCore.send(openNode(), peer.utf8(), peerName.utf8(), path.utf8(), mimeType.utf8(), name.utf8())
      .toString(Charsets.UTF_8)

  override fun pick(kind: PickKind): Promise<String> {
    openNode()
    val target = outgoingFolder()
    val promise = Promise<String>()
    FilePicker.pick(activity, kind, target, io) { result ->
      main.post {
        val json = result.map { picked -> picked?.toJson().orEmpty() }
        if (json.getOrNull() == "") target.deleteRecursively()
        promise.settle(json)
      }
    }
    return promise
  }

  override fun save(path: String, mimeType: String): Promise<SaveDestination> {
    openNode()
    val file = File(path).canonicalFile
    // Only what the node received leaves its folder this way.
    val received = File(folder, "received").canonicalPath + File.separator
    require(file.path.startsWith(received) && file.isFile) { "There's no received file at $path to save." }
    val promise = Promise<SaveDestination>()
    io.execute {
      val saved = runCatching { FileSaver.save(context, file, mimeType) }
      main.post { promise.settle(saved) }
    }
    return promise
  }

  override fun setKeepAwake(isAwake: Boolean) {
    openNode()
    keepAwake(isAwake)
  }

  override fun accept(id: String): Boolean = NodeCore.accept(openNode(), id.utf8())

  override fun decline(id: String): Boolean = NodeCore.decline(openNode(), id.utf8())

  override fun cancel(id: String): Boolean = NodeCore.cancel(openNode(), id.utf8())

  override fun forget(id: String): Boolean = NodeCore.forget(openNode(), id.utf8())

  override fun addPeer(id: String, addresses: String): Boolean =
    NodeCore.addPeer(openNode(), id.utf8(), addresses.utf8())

  override fun writeTestFile(megabytes: Double): Promise<String> {
    openNode()
    require(megabytes > 0 && megabytes % 1.0 == 0.0 && megabytes <= Int.MAX_VALUE) {
      "A test file is a whole number of megabytes, more than 0, not $megabytes."
    }
    val file = File(outgoingFolder(), "test-${megabytes.toInt()}MB.bin")
    val promise = Promise<String>()
    io.execute {
      val written = runCatching {
        TestFile.write(megabytes.toInt(), file)
        file.path
      }
      main.post { promise.settle(written) }
    }
    return promise
  }

  override fun close() {
    checkMainThread()
    lifecycle.removeObserver(foreground)
    keepAwake(false)
    browser?.stop()
    browser = null
    advertiser.stop()
    io.shutdown()
    if (node == 0L) return
    NodeCore.destroy(node)
    node = 0L
  }

  private fun openNode(): Long {
    checkMainThread()
    check(node != 0L) { "The node is closed." }
    return node
  }

  /**
   * A new folder of the node's for a file to send. The node deletes the file once the transfer ends, and the folder,
   * with anything picked and never sent, when it opens next.
   */
  private fun outgoingFolder(): File {
    val outgoing = File(folder, "outgoing/${UUID.randomUUID()}")
    check(outgoing.mkdirs()) { "The folder for a file to send couldn't be made." }
    return outgoing
  }

  /** Keeps the screen on while `isAwake`: Android may freeze an app soon after the screen goes off. */
  private fun keepAwake(isAwake: Boolean) {
    val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
    if (isAwake) {
      activity.window.addFlags(flag)
      return
    }
    activity.window.clearFlags(flag)
  }

  private fun wake() {
    if (node == 0L) return
    NodeCore.networkChanged(node)
    advertise()
    browse()
  }

  /** Called on the node's own threads. */
  private fun hear(event: Int) {
    if (event == NodeListener.TRANSFERS) {
      onChange.callAndForget(Change.TRANSFERS)
      return
    }
    if (event == NodeListener.ADDRESSES) main.post { advertise() }
  }

  private fun advertise() {
    if (node == 0L) return
    val addresses = NodeCore.addresses(node).toString(Charsets.UTF_8)
    advertiser.advertise(name, getId(), NodeCore.port(node), addresses)
  }

  /** Starts browsing for other phones, replacing a browser that may have stopped while the app was away. */
  private fun browse() {
    browser?.stop()
    browser = ServiceBrowser(nsd, ::found)
  }

  private fun found(phones: List<NearbyPhone>) {
    if (node == 0L) return
    val ownId = getId()
    val others = phones.filter { it.id != ownId }
    for (phone in others) {
      // The emulator reaches the Mac's loopback, where iOS simulators advertise themselves, at 10.0.2.2. Nothing on the
      // Mac can dial the emulator, behind its NAT, but a simulator it has dialed can answer, and dial back for a while.
      val addresses = if (isEmulator) phone.addresses.replace("127.0.0.1:", "10.0.2.2:") else phone.addresses
      NodeCore.addPeer(node, phone.id.utf8(), addresses.utf8())
    }
    if (others == nearby) return
    nearby = others
    onChange.callAndForget(Change.NEARBY)
  }

  private fun String.utf8(): ByteArray = toByteArray(Charsets.UTF_8)

  companion object : HybridNativeNodeSpec.Companion {
    private val isEmulator = Build.HARDWARE == "ranchu"
  }
}
