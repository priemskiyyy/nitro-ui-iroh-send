import type { ColorSchemeName } from "nitro-ui-renderer";

import type { PALETTES } from "constants/PALETTES";

export type Palette = (typeof PALETTES)[ColorSchemeName];
