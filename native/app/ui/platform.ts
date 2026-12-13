import { platform, type StyleProp, type ViewStyle } from "nsh";

export const onMacos = platform.os === "macos";
export const onIos = platform.os === "ios";
export const onApple = onMacos || onIos;
export const onAndroid = platform.os === "android";

const TAB_BAR_INSET = 112;
const COMPACT_BOTTOM_INSET = 32;

export function tabBarBottomInset(hidesBar: boolean, desktop: boolean): number {
  if (desktop || hidesBar) return COMPACT_BOTTOM_INSET;
  return TAB_BAR_INSET;
}

export interface HostProps {
  class?: string;
  style?: StyleProp<ViewStyle>;
  testID?: string;
}
