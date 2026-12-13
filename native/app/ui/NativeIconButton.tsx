import { KitGlassButton } from "eq-native";
import type { IconSource } from "shadcn-nsh";
import { IconButton, type IconButtonSize, type IconButtonVariant } from "shadcn-nsh/button";

import { symbolIcon } from "./icons";
import { onApple, type HostProps } from "./platform";

export interface NativeIconButtonProps extends HostProps {
  symbol: string;
  label: string;
  title?: string;
  icon?: IconSource;
  prominent?: boolean;
  disabled?: boolean;
  size?: IconButtonSize;
  variant?: IconButtonVariant;
  onPress?: () => void;
}

export function NativeIconButton(props: NativeIconButtonProps) {
  if (onApple) {
    return (
      <KitGlassButton
        symbol={props.symbol}
        label={props.label}
        title={props.title}
        prominent={props.prominent}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onPress={() => props.onPress?.()}
      />
    );
  }
  return (
    <IconButton
      variant={props.variant ?? "ghost"}
      size={props.size}
      icon={symbolIcon(props.symbol, props.icon)}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      class={props.class}
      style={props.style}
      testID={props.testID}
      onPress={() => props.onPress?.()}
    />
  );
}
