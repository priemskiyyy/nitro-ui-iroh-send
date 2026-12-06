import type { ColorSchemeName } from "nitro-ui-renderer";

const LIGHT = {
  BACKGROUND: "#f2f4f7",
  CARD: "#ffffff",
  INK: "#1b1f24",
  INK_SOFT: "#6b7280",
  LINE: "#e3e6eb",
  ACCENT: "#2f6fde",
  ACCENT_SOFT: "#e6eefc",
  DONE: "#2f9e6b",
  PAUSED: "#c9772b",
  FAILED: "#b4443c",
  WHITE: "#ffffff",
};

/** The app's colors, as the phone's appearance is set. */
export const PALETTES = {
  light: LIGHT,
  dark: {
    BACKGROUND: "#0f1115",
    CARD: "#1b1e24",
    INK: "#eef0f3",
    INK_SOFT: "#9aa1ac",
    LINE: "#2a2e36",
    ACCENT: "#5b8def",
    ACCENT_SOFT: "#1c2a44",
    DONE: "#4cb985",
    PAUSED: "#e0974f",
    FAILED: "#e2685c",
    WHITE: "#ffffff",
  },
} satisfies Record<ColorSchemeName, typeof LIGHT>;
