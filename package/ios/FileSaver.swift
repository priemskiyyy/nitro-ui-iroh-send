internal import Foundation
internal import NitroModules
internal import Photos
internal import UniformTypeIdentifiers

/// Moves received files to where an iPhone keeps them: videos and photos into Photos, anything else into the app's
/// folder in Files.
enum FileSaver {
  /// Moves the file at `url`, of `mimeType`, and calls `completion` with where it went, on any thread.
  static func save(_ url: URL, mimeType: String, completion: @escaping @Sendable (Result<SaveDestination, any Error>) -> Void) {
    guard let resource = photosResource(for: mimeType) else {
      completion(Result { try moveToFiles(url) })
      return
    }
    PHPhotoLibrary.requestAuthorization(for: .addOnly) { status in
      // Without permission for Photos, the file goes to Files rather than nowhere.
      guard status == .authorized || status == .limited else {
        completion(Result { try moveToFiles(url) })
        return
      }
      PHPhotoLibrary.shared().performChanges {
        let options = PHAssetResourceCreationOptions()
        options.shouldMoveFile = true
        options.originalFilename = url.lastPathComponent
        PHAssetCreationRequest.forAsset().addResource(with: resource, fileURL: url, options: options)
      } completionHandler: { isSaved, _ in
        // Photos refuses formats it can't play or show, which Files takes as they are.
        guard isSaved else {
          completion(Result { try moveToFiles(url) })
          return
        }
        completion(.success(.photos))
      }
    }
  }

  /// What Photos takes a file of `mimeType` as, or nil if it doesn't take it.
  private static func photosResource(for mimeType: String) -> PHAssetResourceType? {
    guard let type = UTType(mimeType: mimeType) else {
      return nil
    }
    if type.conforms(to: .movie) {
      return .video
    }
    if type.conforms(to: .image) {
      return .photo
    }
    return nil
  }

  /// Moves the file into the app's Documents, which Files shows under the app's name, without replacing a file of the
  /// same name there: "clip 2.mov" then.
  private static func moveToFiles(_ url: URL) throws -> SaveDestination {
    let documents = try FileManager.default.url(
      for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
    let name = url.deletingPathExtension().lastPathComponent
    let pathExtension = url.pathExtension.isEmpty ? "" : ".\(url.pathExtension)"
    var target = documents.appendingPathComponent(url.lastPathComponent, isDirectory: false)
    var number = 2
    while FileManager.default.fileExists(atPath: target.path) {
      target = documents.appendingPathComponent("\(name) \(number)\(pathExtension)", isDirectory: false)
      number += 1
    }
    try FileManager.default.moveItem(at: url, to: target)
    return .files
  }
}
