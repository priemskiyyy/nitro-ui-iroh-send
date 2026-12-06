import type { z } from "zod";

import type { PHONE } from "./schemas";

/** A phone nearby: its endpoint id, which a send names, and the name its user gave it. */
export type Phone = z.infer<typeof PHONE>;
