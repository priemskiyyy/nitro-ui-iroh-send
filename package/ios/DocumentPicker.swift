internal import Foundation
internal import UIKit
internal import UniformTypeIdentifiers

/// The Files picker, for one file of any kind, which the system copies into the app's container before handing it over.
final class DocumentPicker: NSObject, UIDocumentPickerDelegate {
  private let folder: URL
  private let onPicked: @Sendable (Result<PickedFile?, any Error>) -> Void
  /// Itself, while it shows: UIKit holds a picker's delegate weakly.
  private var showing: NSObject?

  /// Moves the file picked into `folder`, and calls `onPicked` with it, or with nil if none was, on any thread.
  init(folder: URL, onPicked: @escaping @Sendable (Result<PickedFile?, any Error>) -> Void) {
    self.folder = folder
    self.onPicked = onPicked
  }

  func present(from presenter: UIViewController) {
    let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
    picker.delegate = self
    showing = self
    presenter.present(picker, animated: true)
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    showing = nil
    guard let url = urls.first else {
      onPicked(.success(nil))
      return
    }
    let target = folder.appendingPathComponent(url.lastPathComponent, isDirectory: false)
    let mimeType = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType ?? "application/octet-stream"
    DispatchQueue.global(qos: .userInitiated).async { [onPicked] in
      // The copy is the app's own already, so moving it is a rename.
      onPicked(
        Result {
          try FileManager.default.moveItem(at: url, to: target)
          return PickedFile(path: target.path, mimeType: mimeType)
        })
    }
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    showing = nil
    onPicked(.success(nil))
  }
}
