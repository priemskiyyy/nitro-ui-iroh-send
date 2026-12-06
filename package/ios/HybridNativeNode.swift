internal import Foundation
internal import IrohSendCore
internal import NitroModules
internal import UIKit

/// This phone's node, advertised and found through Bonjour. Everything here runs on the main thread, where JavaScript
/// calls in, so the node is never used from two threads at once and never after it's closed. The node's own threads
/// move the files, and only tell this object about it.
final class HybridNativeNode: HybridNativeNodeSpec {
  private var node: Node?
  private var name: String
  private let folder: URL
  private let onChange: any Callback<Change, Void>
  private let advertiser = ServiceAdvertiser()
  private var browser: ServiceBrowser?
  private var nearby: [NearbyPhone] = []
  private var foregroundObserver: (any NSObjectProtocol)?
  private let keepAwake = KeepAwake()

  init(name: String, folderName: String, onChange: any Callback<Change, Void>) throws {
    self.name = name
    self.onChange = onChange
    // Application Support is kept across launches and updates, so a transfer cut by the app being killed picks up
    // again. It's left out of backups: a half-received video has no place in iCloud.
    var folder = try FileManager.default.url(
      for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
    ).appendingPathComponent(folderName, isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    try folder.setResourceValues(values)
    self.folder = folder
    let listener = NodeListener()
    node = try Node(folder: folder.path, listener: listener)
    try super.init()
    listener.onEvent = { [weak self] event in self?.hear(event) }
    advertise()
    browse()
    // iOS suspends the app in the background and may reclaim its sockets, and the Wi-Fi may have changed meanwhile,
    // so coming back the node checks its sockets and addresses, and discovery starts over.
    foregroundObserver = NotificationCenter.default.addObserver(
      forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main
    ) { [weak self] _ in
      self?.wake()
    }
  }

  func getId() throws -> String {
    try openNode().id
  }

  func getNearby() throws -> String {
    try Self.json(nearby)
  }

  func getTransfers() throws -> String {
    try openNode().transfers
  }

  func setName(name: String) throws {
    _ = try openNode()
    self.name = name
    advertise()
  }

  func send(peer: String, peerName: String, path: String, mimeType: String) throws -> String {
    try openNode().send(peer: peer, peerName: peerName, path: path, mimeType: mimeType, sender: name)
  }

  func pick(kind: PickKind) throws -> any Promise<String> {
    _ = try openNode()
    guard let root = try keyWindow().rootViewController else {
      throw RuntimeError("The app's window shows nothing to present a picker from.")
    }
    let folder = try outgoingFolder()
    let promise = Promise_swift__String.pending()
    let onPicked: @Sendable (Result<PickedFile?, any Error>) -> Void = { result in
      DispatchQueue.main.async {
        let json = result.flatMap { picked in
          Result { try picked.map(Self.json) ?? "" }
        }
        if (try? json.get()) == "" {
          try? FileManager.default.removeItem(at: folder)
        }
        promise.settle(with: json)
      }
    }
    if kind == .video {
      VideoPicker(folder: folder, onPicked: onPicked).present(from: root.topmost)
      return promise
    }
    if kind == .file {
      DocumentPicker(folder: folder, onPicked: onPicked).present(from: root.topmost)
      return promise
    }
    throw RuntimeError("There's no picker for \(kind).")
  }

  func save(path: String, mimeType: String) throws -> any Promise<SaveDestination> {
    _ = try openNode()
    let url = URL(fileURLWithPath: path).standardizedFileURL
    // Only what the node received leaves its folder this way.
    let received = folder.appendingPathComponent("received", isDirectory: true).standardizedFileURL.path + "/"
    guard url.path.hasPrefix(received), FileManager.default.fileExists(atPath: url.path) else {
      throw RuntimeError("There's no received file at \(path) to save.")
    }
    let promise = Promise___IrohSend__SaveDestination.pending()
    FileSaver.save(url, mimeType: mimeType) { result in
      DispatchQueue.main.async { promise.settle(with: result) }
    }
    return promise
  }

  func setKeepAwake(isAwake: Bool) throws {
    _ = try openNode()
    keepAwake.set(isAwake)
  }

  func accept(id: String) throws -> Bool {
    try openNode().accept(id: id)
  }

  func decline(id: String) throws -> Bool {
    try openNode().decline(id: id)
  }

  func cancel(id: String) throws -> Bool {
    try openNode().cancel(id: id)
  }

  func forget(id: String) throws -> Bool {
    try openNode().forget(id: id)
  }

  func addPeer(id: String, addresses: String) throws -> Bool {
    try openNode().addPeer(id: id, addresses: addresses)
  }

  func writeTestFile(megabytes: Double) throws -> any Promise<String> {
    _ = try openNode()
    guard let megabytes = Int(exactly: megabytes), megabytes > 0 else {
      throw RuntimeError("A test file is a whole number of megabytes, more than 0, not \(megabytes).")
    }
    let url = try outgoingFolder().appendingPathComponent("test-\(megabytes)MB.bin", isDirectory: false)
    let promise = Promise_swift__String.pending()
    DispatchQueue.global(qos: .userInitiated).async {
      let written = Result {
        try TestFile.write(megabytes: megabytes, to: url)
        return url.path
      }
      DispatchQueue.main.async { promise.settle(with: written) }
    }
    return promise
  }

  func close() throws {
    dispatchPrecondition(condition: .onQueue(.main))
    if let foregroundObserver {
      NotificationCenter.default.removeObserver(foregroundObserver)
    }
    foregroundObserver = nil
    keepAwake.stop()
    browser?.stop()
    browser = nil
    advertiser.stop()
    node?.close()
    node = nil
  }

  private func openNode() throws -> Node {
    dispatchPrecondition(condition: .onQueue(.main))
    guard let node else {
      throw RuntimeError("The node is closed.")
    }
    return node
  }

  /// A new folder of the node's for a file to send. The node deletes the file once the transfer ends, and the folder,
  /// with anything picked and never sent, when it opens next.
  private func outgoingFolder() throws -> URL {
    let url = folder.appendingPathComponent("outgoing/\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
  }

  private func wake() {
    guard let node else {
      return
    }
    node.networkChanged()
    advertise()
    browse()
  }

  /// Called on the node's own threads.
  private func hear(_ event: IrohSendEvent) {
    if event == IROH_SEND_EVENT_TRANSFERS {
      onChange.callAndForget(.transfers)
      return
    }
    if event == IROH_SEND_EVENT_ADDRESSES {
      DispatchQueue.main.async { [weak self] in self?.advertise() }
    }
  }

  private func advertise() {
    guard let node else {
      return
    }
    #if targetEnvironment(simulator)
      // Simulators share the Mac's network stack, whose firewall can drop LAN traffic to apps it hasn't been told to
      // allow. Loopback isn't filtered, and every simulator on the Mac shares it, so that's where they find each other.
      let addresses = "127.0.0.1:\(node.port)"
    #else
      let addresses = node.addresses
    #endif
    advertiser.advertise(name: name, id: node.id, port: node.port, addresses: addresses)
  }

  /// Starts browsing for other phones, replacing a browser that may have stopped while the app was away.
  private func browse() {
    browser?.stop()
    browser = ServiceBrowser { [weak self] found in
      self?.found(found)
    }
  }

  private func found(_ phones: [NearbyPhone]) {
    guard let node else {
      return
    }
    let ownId = node.id
    let others = phones.filter { $0.id != ownId }
    for phone in others {
      _ = node.addPeer(id: phone.id, addresses: phone.addresses)
    }
    guard others != nearby else {
      return
    }
    nearby = others
    onChange.callAndForget(.nearby)
  }

  private static func json(_ value: some Encodable) throws -> String {
    String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
  }
}
