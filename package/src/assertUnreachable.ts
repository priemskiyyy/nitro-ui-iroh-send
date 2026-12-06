/** Ends an if-chain over a union. TypeScript checks that every variant returned before the chain gets here. */
export const assertUnreachable = (value: never): never => {
  throw new Error(`Unexpected value: ${JSON.stringify(value)}`);
};
