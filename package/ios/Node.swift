internal import Foundation
internal import IrohSendCore
internal import NitroModules

/// The Rust node: an iroh endpoint, an iroh-blobs store on disk, and the transfers under way. Only the main thread
/// uses it; its own threads do the networking, the hashing and the writing.
final class Node {
  private var pointer: OpaquePointer?
  /// Retained for as long as Rust may call the listener, which is until the node is destroyed.
  private let listener: Unmanaged<NodeListener>

  /// A node that keeps its key, its store and its transfers in `folder`.
  init(folder: String, listener: NodeListener) throws {
    let retained = Unmanaged.passRetained(listener)
    let created = Self.withBytes(of: folder) { folderBytes in
      iroh_send_node_create(folderBytes.baseAddress, folderBytes.count, NodeListener.trampoline, retained.toOpaque())
    }
    guard let pointer = created else {
      retained.release()
      throw RuntimeError("The node couldn't open its store or a socket on the local network.")
    }
    self.pointer = pointer
    self.listener = retained
  }

  deinit {
    close()
  }

  var id: String {
    guard let pointer else {
      return ""
    }
    return iroh_send_node_id(pointer).consumed()
  }

  var port: UInt16 {
    guard let pointer else {
      return 0
    }
    return iroh_send_node_port(pointer)
  }

  var addresses: String {
    guard let pointer else {
      return ""
    }
    return iroh_send_node_addresses(pointer).consumed()
  }

  var transfers: String {
    guard let pointer else {
      return "[]"
    }
    return iroh_send_node_transfers(pointer).consumed()
  }

  func addPeer(id: String, addresses: String) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: id) { idBytes in
      Self.withBytes(of: addresses) { addressBytes in
        iroh_send_node_add_peer(pointer, idBytes.baseAddress, idBytes.count, addressBytes.baseAddress, addressBytes.count)
      }
    }
  }

  func networkChanged() {
    guard let pointer else {
      return
    }
    iroh_send_node_network_changed(pointer)
  }

  func send(peer: String, peerName: String, path: String, mimeType: String, sender: String) -> String {
    guard let pointer else {
      return ""
    }
    return Self.withBytes(of: peer) { peerBytes in
      Self.withBytes(of: peerName) { peerNameBytes in
        Self.withBytes(of: path) { pathBytes in
          Self.withBytes(of: mimeType) { mimeTypeBytes in
            Self.withBytes(of: sender) { senderBytes in
              iroh_send_node_send(
                pointer, peerBytes.baseAddress, peerBytes.count, peerNameBytes.baseAddress, peerNameBytes.count,
                pathBytes.baseAddress, pathBytes.count, mimeTypeBytes.baseAddress, mimeTypeBytes.count,
                senderBytes.baseAddress, senderBytes.count
              ).consumed()
            }
          }
        }
      }
    }
  }

  func accept(id: String) -> Bool {
    call(iroh_send_node_accept, id: id)
  }

  func decline(id: String) -> Bool {
    call(iroh_send_node_decline, id: id)
  }

  func cancel(id: String) -> Bool {
    call(iroh_send_node_cancel, id: id)
  }

  func forget(id: String) -> Bool {
    call(iroh_send_node_forget, id: id)
  }

  /// Closes every connection and destroys the Rust node. Rust calls the listener no more once this returns.
  func close() {
    guard let pointer else {
      return
    }
    self.pointer = nil
    iroh_send_node_destroy(pointer)
    listener.release()
  }

  /// Calls one of the C functions that take a transfer's id.
  private func call(
    _ function: (OpaquePointer, UnsafePointer<UInt8>?, Int) -> Bool,
    id: String
  ) -> Bool {
    guard let pointer else {
      return false
    }
    return Self.withBytes(of: id) { idBytes in function(pointer, idBytes.baseAddress, idBytes.count) }
  }

  /// Hands Rust a string's UTF-8 bytes, which it copies before returning.
  private static func withBytes<Result>(of text: String, _ body: (UnsafeBufferPointer<UInt8>) -> Result) -> Result {
    var text = text
    return text.withUTF8(body)
  }
}
