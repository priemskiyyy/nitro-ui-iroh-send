internal import NitroModules
internal import UIKit

/// Opens this phone's node. NitroUI calls it on the main thread, where JavaScript runs and UIKit lives.
final class HybridIrohSend: HybridIrohSendSpec {
  static func open(name: String, onChange: any Callback<Change, Void>) throws -> any HybridNativeNodeSpec {
    dispatchPrecondition(condition: .onQueue(.main))
    return try HybridNativeNode(name: name, onChange: onChange)
  }

  static func getDeviceName() throws -> String {
    dispatchPrecondition(condition: .onQueue(.main))
    return UIDevice.current.name
  }
}
