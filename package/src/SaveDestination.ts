/**
 * Where a received file was saved: Photos or the app's folder in Files on iOS, and Movies, Pictures or Downloads,
 * through MediaStore, on Android.
 */
export type SaveDestination =
  "PHOTOS" | "FILES" | "MOVIES" | "PICTURES" | "DOWNLOADS";
