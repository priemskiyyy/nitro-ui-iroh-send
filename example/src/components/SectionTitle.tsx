import type React from "react";
import { Text } from "nitro-ui-renderer";

import { COLORS } from "constants/COLORS";

type SectionTitleProps = {
  title: string;
};

const SectionTitle: React.FunctionComponent<SectionTitleProps> = ({
  title,
}) => (
  <Text fontSize={13} fontWeight="semibold" color={COLORS.INK_SOFT}>
    {title}
  </Text>
);

export default SectionTitle;
