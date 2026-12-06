import { useEffect, useState } from "react";
import { TapGestureRecognizer } from "nitro-ui-renderer";

/** A recognizer for a view's `gestureRecognizers` that calls `onTap` on each tap. */
export const useTapGesture = (onTap: () => void): TapGestureRecognizer[] => {
  // One array for the component's life, since NitroUI attaches the recognizers again whenever the array is a new one.
  const [recognizers] = useState(() => [new TapGestureRecognizer()]);

  useEffect(() => {
    for (const recognizer of recognizers) {
      recognizer.onTap = () => {
        onTap();
      };
    }
  });

  return recognizers;
};
