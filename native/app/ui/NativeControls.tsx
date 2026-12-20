import { View, type JSX, type ViewStyle } from "nsh";
import {
  KitDate,
  KitGlassBar,
  KitMaterial,
  KitPopup,
  KitSearchField,
  KitSlider,
  NativeButton,
  NativeSegmented,
  NativeSwitch,
  SoftEdges,
  type NativeButtonStyle,
  type SoftEdge,
} from "eq-native";
import { ProgressiveBlur, ThemedSurface } from "shadcn-nsh";
import { Button, IconButton, type ButtonVariant } from "shadcn-nsh/button";
import { DatePicker, DatePickerContent, DatePickerTrigger, type DatePickerValue } from "shadcn-nsh/date-picker";
import { Input } from "shadcn-nsh/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "shadcn-nsh/select";
import { Slider, type SliderNumbers } from "shadcn-nsh/slider";
import { Switch } from "shadcn-nsh/switch";
import type { SurfaceLayerName, SurfaceRole } from "shadcn-nsh/theme";
import { Tabs, TabsList, TabsTrigger } from "shadcn-nsh/tabs";

import { symbolIcon } from "./icons";
import { onApple, onIos, onMacos, type HostProps } from "./platform";

const BUTTON_VARIANTS: Record<NativeButtonStyle, ButtonVariant> = {
  filled: "default",
  tinted: "secondary",
  gray: "secondary",
  plain: "ghost",
  glass: "outline",
};

export interface PlatformButtonProps extends HostProps {
  title: string;
  variant?: NativeButtonStyle;
  symbol?: string | null;
  disabled?: boolean;
  onPress?: () => void;
}

export function PlatformButton(props: PlatformButtonProps) {
  if (onApple) {
    return (
      <NativeButton
        title={props.title}
        style={props.variant}
        symbol={props.symbol}
        class={props.class}
        testID={props.testID}
        onPress={() => props.onPress?.()}
      />
    );
  }
  return (
    <Button
      variant={BUTTON_VARIANTS[props.variant ?? "filled"]}
      icon={props.symbol ? symbolIcon(props.symbol) : undefined}
      disabled={props.disabled}
      class={props.class}
      style={props.style}
      testID={props.testID}
      onPress={() => props.onPress?.()}
    >
      {props.title}
    </Button>
  );
}

export interface PlatformSwitchProps extends HostProps {
  on: boolean;
  label?: string;
  disabled?: boolean;
  onChange?: (on: boolean) => void;
}

export function PlatformSwitch(props: PlatformSwitchProps) {
  if (onApple) {
    return (
      <NativeSwitch
        on={props.on}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onChange={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <Switch
      checked={props.on}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      class={props.class}
      style={props.style}
      testID={props.testID}
      onCheckedChange={(checked) => props.onChange?.(checked)}
    />
  );
}

export interface PlatformSegmentedProps extends HostProps {
  items: readonly string[];
  selected: number;
  label?: string;
  onChange?: (index: number) => void;
}

export function PlatformSegmented(props: PlatformSegmentedProps) {
  if (onApple) {
    return (
      <NativeSegmented
        items={[...props.items]}
        selected={props.selected}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onChange={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <Tabs
      value={String(props.selected)}
      class={props.class}
      style={props.style}
      onValueChange={(value) => {
        const next = Number(value);
        if (Number.isInteger(next) && next >= 0 && next < props.items.length) props.onChange?.(next);
      }}
    >
      <TabsList fill accessibilityLabel={props.label} testID={props.testID}>
        <Each of={props.items}>
          {(item, index) => <TabsTrigger value={String(index())}>{item()}</TabsTrigger>}
        </Each>
      </TabsList>
    </Tabs>
  );
}

export interface PlatformSliderProps extends HostProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  label?: string;
  disabled?: boolean;
  onChange?: (value: number) => void;
}

function sliderNumber(value: SliderNumbers): number {
  if (typeof value === "number") return value;
  return value[0];
}

export function PlatformSlider(props: PlatformSliderProps) {
  if (onApple) {
    return (
      <KitSlider
        value={props.value}
        min={props.min}
        max={props.max}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onChange={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <Slider
      value={props.value}
      min={props.min}
      max={props.max}
      step={props.step}
      disabled={props.disabled}
      accessibilityLabel={props.label}
      class={props.class}
      style={props.style}
      testID={props.testID}
      onValueChange={(value) => props.onChange?.(sliderNumber(value))}
    />
  );
}

export interface PlatformPopupProps extends HostProps {
  items: readonly string[];
  selected: number;
  disabled?: readonly number[];
  placeholder?: string;
  label?: string;
  onChange?: (index: number) => void;
}

export function PlatformPopup(props: PlatformPopupProps) {
  if (onApple) {
    return (
      <KitPopup
        items={[...props.items]}
        selected={props.selected}
        disabled={props.disabled ? [...props.disabled] : undefined}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onPress={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <Select
      value={String(props.selected)}
      placeholder={props.placeholder}
      onValueChange={(value) => {
        if (value !== null) props.onChange?.(Number(value));
      }}
    >
      <SelectTrigger
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
      >
        <SelectValue placeholder={props.placeholder} />
      </SelectTrigger>
      <SelectContent>
        <Each of={props.items}>
          {(item, index) => (
            <SelectItem value={String(index())} disabled={props.disabled?.includes(index())}>
              {item()}
            </SelectItem>
          )}
        </Each>
      </SelectContent>
    </Select>
  );
}

export interface PlatformDateProps extends HostProps {
  value: number | null;
  calendar?: boolean;
  placeholder?: string;
  label?: string;
  onChange?: (epochSeconds: number) => void;
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

export function epochToIsoDate(epochSeconds: number | null): string | null {
  if (epochSeconds === null) return null;
  const date = new Date(epochSeconds * 1000);
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

export function isoDateToEpoch(value: DatePickerValue): number | null {
  if (typeof value !== "string") return null;
  const [year, month, day] = value.split("-").map(Number);
  if (year === undefined || month === undefined || day === undefined) return null;
  const time = new Date(year, month - 1, day).getTime();
  if (Number.isNaN(time)) return null;
  return time / 1000;
}

export function PlatformDate(props: PlatformDateProps) {
  if (onApple) {
    return (
      <KitDate
        value={props.value}
        calendar={props.calendar}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onChange={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <DatePicker
      value={epochToIsoDate(props.value)}
      placeholder={props.placeholder}
      onValueChange={(value) => {
        const epoch = isoDateToEpoch(value);
        if (epoch !== null) props.onChange?.(epoch);
      }}
    >
      <DatePickerTrigger
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
      />
      <DatePickerContent />
    </DatePicker>
  );
}

export interface PlatformSearchFieldProps extends HostProps {
  text: string;
  placeholder?: string;
  label?: string;
  onChange?: (text: string) => void;
}

export function PlatformSearchField(props: PlatformSearchFieldProps) {
  if (onApple) {
    return (
      <KitSearchField
        text={props.text}
        placeholder={props.placeholder}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onChange={(event) => props.onChange?.(event.value)}
      />
    );
  }
  return (
    <Input
      value={props.text}
      placeholder={props.placeholder}
      accessibilityLabel={props.label}
      class={props.class ? `rounded-full ${props.class}` : "rounded-full"}
      style={props.style}
      testID={props.testID}
      onValueChange={(value) => props.onChange?.(value)}
    />
  );
}

export interface GlassBarItem {
  symbol: string;
  label: string;
}

export interface PlatformGlassBarProps extends HostProps {
  items: readonly GlassBarItem[];
  clear?: boolean;
  onPress?: (index: number) => void;
}

export function PlatformGlassBar(props: PlatformGlassBarProps) {
  if (onApple) {
    return (
      <KitGlassBar
        symbols={props.items.map((item) => item.symbol)}
        labels={props.items.map((item) => item.label)}
        clear={props.clear}
        class={props.class}
        style={props.style}
        testID={props.testID}
        onPress={(event) => props.onPress?.(event.value)}
      />
    );
  }
  return (
    <ThemedSurface
      layer="dock"
      class={`flex-row items-center gap-1 rounded-full p-1 ${props.class ?? ""}`}
      style={props.style}
      testID={props.testID}
    >
      <Each of={props.items}>
        {(item, index) => (
          <IconButton
            variant="ghost"
            icon={symbolIcon(item().symbol)}
            accessibilityLabel={item().label}
            onPress={() => props.onPress?.(index())}
          />
        )}
      </Each>
    </ThemedSurface>
  );
}

export interface PlatformMaterialProps extends HostProps {
  material: string;
  role?: SurfaceRole;
  children?: JSX.Element;
}

const LAYER_OF_ROLE: Record<Exclude<SurfaceRole, "card" | "inset">, SurfaceLayerName> = {
  chrome: "chrome",
  glass: "dock",
  modal: "modal",
  overlay: "toast",
  hint: "tooltip",
};

export function PlatformMaterial(props: PlatformMaterialProps) {
  if (onMacos) {
    return (
      <View class={`relative ${props.class ?? ""}`} style={props.style} testID={props.testID}>
        <KitMaterial material={props.material} class="absolute inset-0" />
        {props.children}
      </View>
    );
  }
  const role = props.role ?? "chrome";
  if (role === "card" || role === "inset") {
    return (
      <ThemedSurface role={role} class={props.class} style={props.style} testID={props.testID}>
        {props.children}
      </ThemedSurface>
    );
  }
  return (
    <ThemedSurface layer={LAYER_OF_ROLE[role]} class={props.class} style={props.style} testID={props.testID}>
      {props.children}
    </ThemedSurface>
  );
}

export interface PlatformSoftEdgesProps {
  edge?: SoftEdge;
  height?: number;
  blur?: number;
  testID?: string;
}

const DEFAULT_SOFT_EDGE_HEIGHT = 64;

function softEdgeStyle(edge: SoftEdge, height: number): ViewStyle {
  if (edge === "bottom") return { position: "absolute", left: 0, right: 0, bottom: 0, height };
  return { position: "absolute", left: 0, right: 0, top: 0, height };
}

export function PlatformSoftEdges(props: PlatformSoftEdgesProps) {
  if (onIos) {
    return <SoftEdges edge={props.edge} height={props.height ?? DEFAULT_SOFT_EDGE_HEIGHT} testID={props.testID} />;
  }
  return (
    <ProgressiveBlur
      edge={props.edge ?? "top"}
      blur={props.blur}
      style={softEdgeStyle(props.edge ?? "top", props.height ?? DEFAULT_SOFT_EDGE_HEIGHT)}
      testID={props.testID}
    />
  );
}
