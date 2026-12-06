internal import Foundation
internal import IrohSendCore

/// Hears a Rust node's events, on the node's own threads, and hands them to whoever set `onEvent`.
final class NodeListener: @unchecked Sendable {
  /// The C function Rust calls, with a retained listener as its context.
  static let trampoline: IrohSendListener = { context, event in
    guard let context else {
      return
    }
    Unmanaged<NodeListener>.fromOpaque(context).takeUnretainedValue().hear(event)
  }

  private let lock = NSLock()
  private var handler: ((IrohSendEvent) -> Void)?

  /// Set once the listener's owner exists, which is after the node is created.
  var onEvent: ((IrohSendEvent) -> Void)? {
    get { lock.withLock { handler } }
    set { lock.withLock { handler = newValue } }
  }

  private func hear(_ event: IrohSendEvent) {
    onEvent?(event)
  }
}
