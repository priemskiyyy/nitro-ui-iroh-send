import { AVATAR_COLORS } from "constants/AVATAR_COLORS";

/** A phone's color, from its endpoint id, which is hex. */
export const avatarColorOf = (id: string) =>
  AVATAR_COLORS[parseInt(id.slice(0, 2), 16) % AVATAR_COLORS.length] ??
  AVATAR_COLORS[0];
