/** A name's first letter, for a phone's circle, whole if it's an emoji or an accented letter. */
export const initialOf = (name: string) =>
  Array.from(name.trim()).at(0)?.toUpperCase() ?? "?";
