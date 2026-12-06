/// A phone discovery found. JavaScript gets its id and its name; the node gets its id and its addresses.
struct NearbyPhone: Encodable, Equatable {
  let id: String
  let name: String
  let addresses: String

  private enum CodingKeys: String, CodingKey {
    case id
    case name
  }
}
