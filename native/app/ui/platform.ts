import { platform, type StyleProp, type ViewStyle } from "nsh";

export const onMacos = platform.os === "macos";
export const onIos = platform.os === "ios";
export const onApple = onMacos || onIos;
export const onAndroid = platform.os === "android";

export interface HostProps {
  class?: string;
  style?: StyleProp<ViewStyle>;
  testID?: string;
}
