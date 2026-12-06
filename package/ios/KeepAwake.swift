internal import UIKit

/// Keeps the screen on while a transfer is under way, since iOS suspends an app soon after the screen locks, and asks
/// for the background time iOS gives an app that leaves the screen mid-task, about half a minute. Main thread only.
final class KeepAwake {
  private var isOn = false
  private var backgroundTask: UIBackgroundTaskIdentifier = .invalid
  private var observers: [any NSObjectProtocol] = []

  init() {
    let center = NotificationCenter.default
    observers = [
      center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) {
        [weak self] _ in
        self?.beginBackgroundTime()
      },
      center.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) {
        [weak self] _ in
        self?.endBackgroundTime()
      },
    ]
  }

  func set(_ isOn: Bool) {
    dispatchPrecondition(condition: .onQueue(.main))
    self.isOn = isOn
    UIApplication.shared.isIdleTimerDisabled = isOn
    if !isOn {
      endBackgroundTime()
    }
  }

  func stop() {
    set(false)
    for observer in observers {
      NotificationCenter.default.removeObserver(observer)
    }
    observers = []
  }

  private func beginBackgroundTime() {
    guard isOn, backgroundTask == .invalid else {
      return
    }
    backgroundTask = UIApplication.shared.beginBackgroundTask(withName: "Sending a file") { [weak self] in
      self?.endBackgroundTime()
    }
  }

  private func endBackgroundTime() {
    guard backgroundTask != .invalid else {
      return
    }
    UIApplication.shared.endBackgroundTask(backgroundTask)
    backgroundTask = .invalid
  }
}
