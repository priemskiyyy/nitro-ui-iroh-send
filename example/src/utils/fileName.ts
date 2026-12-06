/** The last part of a path: a picked file's name. */
export const fileName = (path: string) => path.split("/").at(-1) ?? path;
