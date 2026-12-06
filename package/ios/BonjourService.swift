/// The DNS-SD service phones advertise and browse for, as Info.plist's NSBonjourServices lists it, and the keys of
/// its TXT record. The record carries the phone's name, its endpoint id and its addresses, so finding a phone needs no
/// further lookup.
enum BonjourService {
  static let type = "_irohsend._udp"
  static let nameKey = "name"
  static let idKey = "id"
  static let addressesKey = "addrs"
  /// The most of a phone's name a TXT record carries, in bytes, with the id and the addresses in the same packet.
  static let maxNameLength = 63
}
