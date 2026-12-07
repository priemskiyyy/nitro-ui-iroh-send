/** Seconds as a phone says how long is left, rounded up: "12 s left", "3 min left". */
export const formatTimeLeft = (seconds: number) =>
  seconds < 60
    ? `${Math.ceil(seconds).toString()} s left`
    : `${Math.ceil(seconds / 60).toString()} min left`;
