/// A file copied in from a picker, as JavaScript gets it: where it is, and its type.
struct PickedFile: Encodable, Sendable {
  let path: String
  let mimeType: String
}
