import type { JSX } from "nsh";
import { Keyboard, Scroll, Text, View } from "nsh";
import { Button, type ButtonVariant } from "shadcn-nsh/button";
import { Pressable } from "shadcn-nsh";

import { NativeActionMenu, PlatformSegmented, PlatformSlider, PlatformSwitch, tabBarBottomInset } from "../../ui";
import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";

export function dismissKeyboard(): void {
  Keyboard.dismiss();
}

export function SettingsPage(props: { children?: JSX.Element; testID?: string }): JSX.Element {
  const bottomPad = () => tabBarBottomInset(activeTabHidesBar(), isDesktopLayout());
  return (
    <Scroll
      class="flex-1 bg-background"
      keyboardDismissMode="interactive"
      keyboardShouldPersistTaps="handled"
      testID={props.testID}
    >
      <View class="gap-5 px-4 pt-4" style={{ paddingBottom: bottomPad() }} onPress={dismissKeyboard}>
        {props.children}
      </View>
    </Scroll>
  );
}

export function Intro(props: { text: string }): JSX.Element {
  return <Text class="px-1 text-sm text-muted-foreground">{props.text}</Text>;
}

export function Section(props: { title?: string; note?: string; bare?: boolean; children?: JSX.Element; testID?: string }): JSX.Element {
  return (
    <View class="gap-2" testID={props.testID}>
      <If when={props.title}>
        <Text role="header" class="px-1 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
          {props.title}
        </Text>
      </If>
      <If
        when={props.bare === true}
        else={<View class="overflow-hidden rounded-xl border border-border bg-card">{props.children}</View>}
      >
        <View>{props.children}</View>
      </If>
      <If when={props.note}>
        <Text class="px-1 text-xs text-muted-foreground">{props.note}</Text>
      </If>
    </View>
  );
}

function RowText(props: { title: string; note?: string | null; tone?: "default" | "destructive" }): JSX.Element {
  const titleClass = () => (props.tone === "destructive" ? "text-base text-destructive" : "text-base text-foreground");
  return (
    <View class="flex-1 gap-0.5">
      <Text class={titleClass()}>{props.title}</Text>
      <If when={props.note}>
        <Text class="text-xs text-muted-foreground">{props.note}</Text>
      </If>
    </View>
  );
}

function rowBorder(last: boolean | undefined): string {
  if (last === true) return "";
  return "border-b border-border ";
}

export function Row(props: { title: string; note?: string | null; last?: boolean; children?: JSX.Element; testID?: string }): JSX.Element {
  return (
    <View class={`min-h-12 flex-row items-center gap-3 ${rowBorder(props.last)}px-4 py-3`} testID={props.testID}>
      <RowText title={props.title} note={props.note} />
      {props.children}
    </View>
  );
}

export function ValueRow(props: { title: string; value: string; last?: boolean; testID?: string }): JSX.Element {
  return (
    <Row title={props.title} last={props.last} testID={props.testID}>
      <Text class="text-sm text-muted-foreground">{props.value}</Text>
    </Row>
  );
}

export function PressRow(props: {
  title: string;
  note?: string | null;
  trailing?: string;
  checked?: boolean;
  tone?: "default" | "destructive";
  role?: "link" | "button";
  disabled?: boolean;
  last?: boolean;
  testID?: string;
  onPress: () => void;
}): JSX.Element {
  return (
    <Pressable
      role={props.role ?? "button"}
      accessibilityLabel={props.title}
      accessibilityState={{ selected: props.checked === true, disabled: props.disabled === true }}
      disabled={props.disabled}
      testID={props.testID}
      onPress={() => props.onPress()}
    >
      <View class={`min-h-12 flex-row items-center gap-3 ${rowBorder(props.last)}px-4 py-3`}>
        <RowText title={props.title} note={props.note} tone={props.tone} />
        <If when={props.trailing}>
          <Text class="text-sm text-muted-foreground">{props.trailing}</Text>
        </If>
        <If when={props.checked === true}>
          <Text class="text-base font-semibold text-primary">✓</Text>
        </If>
      </View>
    </Pressable>
  );
}

export function LinkRow(props: { title: string; note?: string | null; value?: string; to: string; last?: boolean; testID?: string }): JSX.Element {
  return (
    <PressRow
      title={props.title}
      note={props.note}
      trailing={`${props.value ?? ""} ›`.trim()}
      role="link"
      last={props.last}
      testID={props.testID}
      onPress={() => openRoute(props.to)}
    />
  );
}

export function SwitchRow(props: {
  title: string;
  note?: string | null;
  on: boolean;
  disabled?: boolean;
  last?: boolean;
  testID?: string;
  onChange: (on: boolean) => void;
}): JSX.Element {
  return (
    <Row title={props.title} note={props.note} last={props.last}>
      <PlatformSwitch
        on={props.on}
        label={props.title}
        disabled={props.disabled}
        testID={props.testID}
        onChange={(on) => props.onChange(on)}
      />
    </Row>
  );
}

export function ChoiceRow(props: {
  title: string;
  note?: string | null;
  items: readonly string[];
  selected: number;
  last?: boolean;
  testID?: string;
  onSelect: (index: number) => void;
}): JSX.Element {
  const current = () => props.items[props.selected] ?? "";
  return (
    <Row title={props.title} note={props.note} last={props.last}>
      <View class="flex-row items-center gap-1">
        <Text class="text-sm text-muted-foreground">{current()}</Text>
        <NativeActionMenu
          label={props.title}
          title={props.title}
          symbol="chevron.down"
          testID={props.testID}
          items={props.items.map((title, index) => ({ title, checked: index === props.selected }))}
          onSelect={(choice) => props.onSelect(choice.index)}
        />
      </View>
    </Row>
  );
}

export function SliderRow(props: {
  title: string;
  value: number;
  min: number;
  max: number;
  step: number;
  last?: boolean;
  testID?: string;
  onChange: (value: number) => void;
}): JSX.Element {
  return (
    <View class={`gap-2 ${rowBorder(props.last)}px-4 py-3`}>
      <View class="flex-row items-center justify-between">
        <Text class="text-base text-foreground">{props.title}</Text>
        <Text class="text-sm text-muted-foreground">{String(props.value)}</Text>
      </View>
      <PlatformSlider
        value={props.value}
        min={props.min}
        max={props.max}
        step={props.step}
        label={props.title}
        testID={props.testID}
        onChange={(value) => props.onChange(Math.round(value / props.step) * props.step)}
      />
    </View>
  );
}

export function SegmentRow(props: {
  label: string;
  items: readonly string[];
  selected: number;
  inset?: boolean;
  testID?: string;
  onChange: (index: number) => void;
}): JSX.Element {
  return (
    <View class={props.inset === true ? "px-4 py-3" : ""}>
      <PlatformSegmented
        class="w-full"
        items={props.items}
        selected={props.selected}
        label={props.label}
        testID={props.testID}
        onChange={(index) => props.onChange(index)}
      />
    </View>
  );
}

export function ActionButton(props: {
  title: string;
  busyTitle?: string;
  busy?: boolean;
  disabled?: boolean;
  variant?: ButtonVariant;
  testID?: string;
  onPress: () => void;
}): JSX.Element {
  const label = () => (props.busy === true && props.busyTitle !== undefined ? props.busyTitle : props.title);
  return (
    <Button
      variant={props.variant ?? "default"}
      disabled={props.disabled === true || props.busy === true}
      testID={props.testID}
      onPress={() => props.onPress()}
    >
      {label()}
    </Button>
  );
}

export function StatusLine(props: { text: string | null; tone?: "muted" | "error" | "success"; testID?: string }): JSX.Element {
  const toneClass = () => {
    if (props.tone === "error") return "text-sm text-destructive";
    if (props.tone === "success") return "text-sm text-success";
    return "text-sm text-muted-foreground";
  };
  return (
    <If when={props.text}>
      <Text class={toneClass()} role={props.tone === "error" ? "alert" : undefined} testID={props.testID}>
        {props.text}
      </Text>
    </If>
  );
}
