import type React from "react";
import { Text } from "nitro-ui-renderer";

import { useColors } from "hooks/useColors";

type SectionTitleProps = {
  title: string;
};

const SectionTitle: React.FunctionComponent<SectionTitleProps> = ({
  title,
}) => {
  const colors = useColors();

  return (
    <Text fontSize={13} fontWeight="semibold" color={colors.INK_SOFT}>
      {title}
    </Text>
  );
};

export default SectionTitle;
