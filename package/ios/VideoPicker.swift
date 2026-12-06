internal import Foundation
internal import NitroModules
internal import PhotosUI
internal import UIKit
internal import UniformTypeIdentifiers

/// Photos' picker, for one video, which hands it over as a file, as it's stored, never in memory. The picker runs in
/// a process of its own, so the app needs no permission to read Photos.
final class VideoPicker: NSObject, PHPickerViewControllerDelegate {
  private let folder: URL
  private let onPicked: @Sendable (Result<PickedFile?, any Error>) -> Void
  /// Itself, while it shows: UIKit holds a picker's delegate weakly.
  private var showing: NSObject?

  /// Moves the video picked into `folder`, and calls `onPicked` with it, or with nil if none was, on any thread.
  init(folder: URL, onPicked: @escaping @Sendable (Result<PickedFile?, any Error>) -> Void) {
    self.folder = folder
    self.onPicked = onPicked
  }

  func present(from presenter: UIViewController) {
    var configuration = PHPickerConfiguration()
    configuration.filter = .videos
    configuration.selectionLimit = 1
    // The video as it's stored, HEVC and all, rather than transcoded to a more compatible format first, which takes
    // minutes for a long one.
    configuration.preferredAssetRepresentationMode = .current
    let picker = PHPickerViewController(configuration: configuration)
    picker.delegate = self
    showing = self
    presenter.present(picker, animated: true)
  }

  func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
    picker.dismiss(animated: true)
    showing = nil
    guard let provider = results.first?.itemProvider,
      let type = provider.registeredTypeIdentifiers.compactMap(UTType.init).first(where: { $0.conforms(to: .movie) })
    else {
      onPicked(.success(nil))
      return
    }
    let suggestedName = provider.suggestedName
    provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { [folder, onPicked] url, error in
      // The file is deleted once this returns, so it's moved first: within the app's container, a rename, whatever its
      // size.
      onPicked(
        Result {
          guard let url else {
            throw error ?? RuntimeError("Photos handed over no file for the video.")
          }
          let name = suggestedName.map { "\($0).\(url.pathExtension)" } ?? url.lastPathComponent
          let target = folder.appendingPathComponent(name, isDirectory: false)
          try FileManager.default.moveItem(at: url, to: target)
          return PickedFile(path: target.path, mimeType: type.preferredMIMEType ?? "video/quicktime")
        })
    }
  }
}
