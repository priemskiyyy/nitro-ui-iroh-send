import type React from "react";
import { View } from "nitro-ui-renderer";

type ProgressBarProps = {
  /** From 0 to 1. */
  progress: number;
  color: string;
};

const ProgressBar: React.FunctionComponent<ProgressBarProps> = ({
  progress,
  color,
}) => {
  const done = Math.min(Math.max(progress, 0), 1);

  return (
    <View
      layout={{ height: 6, flexDirection: "row" }}
      style={{ background: "#e3e6eb", cornerRadius: 3 }}
    >
      <View
        layout={{ flex: done }}
        style={{ background: color, cornerRadius: 3 }}
      />
      <View layout={{ flex: 1 - done }} />
    </View>
  );
};

export default ProgressBar;
