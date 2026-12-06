internal import NitroModules
internal import UIKit

/// The window the app is in, where the pickers come up.
func keyWindow() throws -> UIWindow {
  let windows = UIApplication.shared.connectedScenes
    .compactMap { $0 as? UIWindowScene }
    .flatMap(\.windows)
  guard let window = windows.first(where: \.isKeyWindow) ?? windows.first else {
    throw RuntimeError("A picker needs the app's window, and it has none.")
  }
  return window
}
