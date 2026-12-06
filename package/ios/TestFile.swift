internal import Foundation

/// Files of bytes that don't repeat, for sending in tests and measurements: video compresses nothing away either.
enum TestFile {
  /// Writes `megabytes` megabytes to `url`, a megabyte at a time, so the file is never in memory whole.
  static func write(megabytes: Int, to url: URL) throws {
    FileManager.default.createFile(atPath: url.path, contents: nil)
    let handle = try FileHandle(forWritingTo: url)
    defer { try? handle.close() }
    var state: UInt64 = 0x9e37_79b9_7f4a_7c15
    var buffer = [UInt64](repeating: 0, count: 1024 * 1024 / 8)
    for _ in 0..<megabytes {
      for index in buffer.indices {
        state ^= state << 13
        state ^= state >> 7
        state ^= state << 17
        buffer[index] = state
      }
      try buffer.withUnsafeBytes { bytes in try handle.write(contentsOf: bytes) }
    }
  }
}
