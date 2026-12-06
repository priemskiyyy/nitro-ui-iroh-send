/**
 * A readable snapshot with change notifications. `subscribe` never calls back at once, and a listener receives no
 * payload: it reads the latest value with `get`. The snapshot stays the same object until it changes, so it works
 * with `useSyncExternalStore` as it is.
 *
 * @example
 * ```ts
 * const stop = board.cards.subscribe(() => console.log(Object.keys(board.cards.get()).length));
 * ```
 */
export type ObservableValue<TValue> = {
  get: () => TValue;
  subscribe: (listener: () => void) => () => void;
};
