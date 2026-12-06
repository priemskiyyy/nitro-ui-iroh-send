import { useSyncExternalStore } from "react";

import type { ObservableValue } from "./ObservableValue";

/** The phones nearby or the transfers, re-rendering when they change. */
export const useObserved = <TValue>(value: ObservableValue<TValue>) =>
  useSyncExternalStore(value.subscribe, value.get);
