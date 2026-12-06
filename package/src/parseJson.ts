import type { z } from "zod";

/** `json` parsed and checked against `schema`, or undefined if it's not JSON or doesn't match. */
export const parseJson = <TSchema extends z.ZodType>(
  json: string,
  schema: TSchema
): z.infer<TSchema> | undefined => {
  try {
    const parsed = schema.safeParse(JSON.parse(json));
    return parsed.success ? parsed.data : undefined;
  } catch {
    return undefined;
  }
};
