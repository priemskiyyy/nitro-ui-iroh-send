internal import Foundation
internal import NitroModules
internal import UIKit

/// Opens this phone's node. NitroUI calls it on the main thread, where JavaScript runs and UIKit lives.
final class HybridIrohSend: HybridIrohSendSpec {
  /// Where the name the user chose is kept.
  private static let nameKey = "IrohSendDeviceName"

  static func open(name: String, folderName: String, onChange: any Callback<Change, Void>) throws
    -> any HybridNativeNodeSpec
  {
    dispatchPrecondition(condition: .onQueue(.main))
    return try HybridNativeNode(name: name, folderName: folderName, onChange: onChange)
  }

  static func getDeviceName() throws -> String {
    dispatchPrecondition(condition: .onQueue(.main))
    return UserDefaults.standard.string(forKey: nameKey) ?? UIDevice.current.name
  }

  static func setDeviceName(name: String) throws {
    dispatchPrecondition(condition: .onQueue(.main))
    UserDefaults.standard.set(name, forKey: nameKey)
  }
}
