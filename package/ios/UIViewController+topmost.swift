internal import UIKit

extension UIViewController {
  /// The view controller presented last above this one, which a picker is presented from.
  var topmost: UIViewController {
    guard let presentedViewController else {
      return self
    }
    return presentedViewController.topmost
  }
}
