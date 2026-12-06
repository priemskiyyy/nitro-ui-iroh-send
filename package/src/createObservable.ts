import type { ObservableValue } from "./ObservableValue";

/** An observable value, and the setter that changes it and tells its listeners. Setting the same value does nothing. */
export const createObservable = <TValue>(initial: TValue) => {
  let value = initial;
  const listeners = new Set<() => void>();

  const observable: ObservableValue<TValue> = {
    get: () => value,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };

  const set = (next: TValue) => {
    if (Object.is(next, value)) {
      return;
    }
    value = next;
    for (const listener of [...listeners]) {
      listener();
    }
  };

  return { observable, set };
};
