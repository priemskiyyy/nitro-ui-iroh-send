import { useColorScheme } from "nitro-ui-renderer";

import { PALETTES } from "constants/PALETTES";

/** The palette for the phone's light or dark appearance, following it as it changes. */
export const useColors = () => PALETTES[useColorScheme()];
