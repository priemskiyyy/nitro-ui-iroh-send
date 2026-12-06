internal import NitroModules

extension Promise {
  /// Resolves with what `result` holds, or rejects with its error.
  func settle(with result: Result<T, any Error>) {
    do {
      resolve(result: try result.get())
    } catch {
      reject(error: error)
    }
  }
}
