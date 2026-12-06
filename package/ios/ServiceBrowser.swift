internal import Foundation
internal import Network

/// Browses for other phones through Bonjour, and passes on every phone found, with its name, id and addresses from
/// its TXT record, again whenever the set or a record changes, on the main thread, where the node is used. Results
/// come rarely, so the main thread can take them. The phone itself is found too, and left to the caller.
final class ServiceBrowser {
  private let browser: NWBrowser

  init(onChange: @escaping (_ found: [NearbyPhone]) -> Void) {
    browser = NWBrowser(for: .bonjourWithTXTRecord(type: BonjourService.type, domain: nil), using: NWParameters())
    browser.browseResultsChangedHandler = { results, _ in
      onChange(
        results.compactMap { result in
          guard case .bonjour(let record) = result.metadata, let id = record[BonjourService.idKey],
            let addresses = record[BonjourService.addressesKey]
          else {
            return nil
          }
          return NearbyPhone(id: id, name: record[BonjourService.nameKey] ?? "", addresses: addresses)
        })
    }
    browser.start(queue: .main)
  }

  func stop() {
    browser.cancel()
  }
}
