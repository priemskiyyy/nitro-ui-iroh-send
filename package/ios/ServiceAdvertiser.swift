internal import Foundation
internal import dnssd

/// Advertises the node through Bonjour's DNS-SD API, which mDNSResponder serves. Unlike multicast from the app's own
/// sockets, this needs no multicast entitlement, only NSBonjourServices and the user's local network permission.
final class ServiceAdvertiser: @unchecked Sendable {
  /// Every registration is made and deallocated on this queue, as DNS-SD asks of one set to a dispatch queue.
  private let queue = DispatchQueue(label: "nitro-ui-iroh-send.advertiser")
  private var registration: DNSServiceRef?

  /// Advertises the node, replacing what was advertised before. The service is named after the start of the id, which
  /// Bonjour renames should another phone have taken it; the phone's name goes in the TXT record, where any name fits.
  func advertise(name: String, id: String, port: UInt16, addresses: String) {
    let record = Self.txtRecord([
      (BonjourService.nameKey, Self.truncated(name, toBytes: BonjourService.maxNameLength)),
      (BonjourService.idKey, id), (BonjourService.addressesKey, addresses),
    ])
    let serviceName = String(id.prefix(16))
    queue.async { [self] in
      deallocate()
      var service: DNSServiceRef?
      let error = record.withUnsafeBytes { bytes in
        DNSServiceRegister(
          &service, 0, 0, serviceName, BonjourService.type, nil, nil, port.bigEndian, UInt16(bytes.count),
          bytes.baseAddress, nil, nil)
      }
      guard error == kDNSServiceErr_NoError, let service else {
        return
      }
      DNSServiceSetDispatchQueue(service, queue)
      registration = service
    }
  }

  func stop() {
    queue.async { [self] in deallocate() }
  }

  private func deallocate() {
    guard let registration else {
      return
    }
    DNSServiceRefDeallocate(registration)
    self.registration = nil
  }

  /// A TXT record's bytes: each `key=value` string after its length in one byte. Strings over 255 bytes don't fit
  /// and are left out; Rust keeps the addresses under that.
  private static func txtRecord(_ entries: [(String, String)]) -> [UInt8] {
    entries.flatMap { key, value -> [UInt8] in
      let entry = Array("\(key)=\(value)".utf8)
      guard let length = UInt8(exactly: entry.count) else {
        return []
      }
      return [length] + entry
    }
  }

  /// `text`, cut at a character so that it takes at most `limit` bytes of UTF-8.
  private static func truncated(_ text: String, toBytes limit: Int) -> String {
    var result = ""
    for character in text {
      guard result.utf8.count + character.utf8.count <= limit else {
        break
      }
      result.append(character)
    }
    return result
  }
}
