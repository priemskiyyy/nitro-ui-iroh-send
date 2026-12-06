internal import IrohSendCore

extension IrohSendString {
  /// The string's text, after which Rust's copy is freed.
  func consumed() -> String {
    defer { iroh_send_string_free(self) }
    guard let data, length > 0 else {
      return ""
    }
    return String(decoding: UnsafeBufferPointer(start: data, count: length), as: UTF8.self)
  }
}
