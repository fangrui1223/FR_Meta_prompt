import {
  createDarkTheme,
  createLightTheme,
  type BrandVariants,
  type Theme,
} from "@fluentui/react-components";

const yuancipuBrand: BrandVariants = {
  10: "#090724",
  20: "#17123E",
  30: "#251B58",
  40: "#332471",
  50: "#422D8A",
  60: "#5138A2",
  70: "#6045B9",
  80: "#6C54CF",
  90: "#7963E2",
  100: "#8773F2",
  110: "#9685FB",
  120: "#A698FF",
  130: "#B7ABFF",
  140: "#C8BEFF",
  150: "#DAD3FF",
  160: "#ECE9FF",
};

function withYuancipuTypography(theme: Theme): Theme {
  return {
    ...theme,
    fontFamilyBase: '"Segoe UI Variable Text", "Microsoft YaHei UI", sans-serif',
    fontFamilyMonospace: '"Cascadia Code", "Microsoft YaHei UI", monospace',
    borderRadiusMedium: "10px",
    borderRadiusLarge: "14px",
    borderRadiusXLarge: "18px",
  };
}

export const yuancipuLightTheme = withYuancipuTypography(createLightTheme(yuancipuBrand));
export const yuancipuDarkTheme = withYuancipuTypography(createDarkTheme(yuancipuBrand));
