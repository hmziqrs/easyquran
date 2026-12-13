import { KitMenu, type KitMenuChild } from "eq-native";
import type { IconSource } from "shadcn-nsh";
import type { ButtonVariant } from "shadcn-nsh/button";
import {
  Menu,
  MenuCheckboxItem,
  MenuContent,
  MenuItem,
  MenuLabel,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  MenuTrigger,
} from "shadcn-nsh/menu";

import { symbolIcon } from "./icons";
import { onApple, type HostProps } from "./platform";

export interface ActionMenuChild {
  title: string;
  checked?: boolean;
}

export interface ActionMenuItem {
  title: string;
  checked?: boolean;
  destructive?: boolean;
  children?: readonly ActionMenuChild[];
}

export interface ActionMenuChoice {
  index: number;
  child: number | null;
}

export interface NativeActionMenuProps extends HostProps {
  items: readonly ActionMenuItem[];
  symbol?: string;
  icon?: IconSource;
  label: string;
  title?: string;
  placeholder?: string;
  variant?: ButtonVariant;
  onSelect?: (choice: ActionMenuChoice) => void;
}

const DEFAULT_SYMBOL = "ellipsis.circle";

function indexesWhere<T>(list: readonly T[], test: (entry: T) => boolean): number[] {
  const out: number[] = [];
  list.forEach((entry, index) => {
    if (test(entry)) out.push(index);
  });
  return out;
}

function kitChildren(items: readonly ActionMenuItem[]): KitMenuChild[] {
  return items.map((item) => {
    const children = item.children ?? [];
    return {
      items: children.map((child) => child.title),
      checked: indexesWhere(children, (child) => child.checked === true),
    };
  });
}

function AppleActionMenu(props: NativeActionMenuProps) {
  return (
    <KitMenu
      items={props.items.map((item) => item.title)}
      checked={indexesWhere(props.items, (item) => item.checked === true)}
      destructive={indexesWhere(props.items, (item) => item.destructive === true)}
      children={kitChildren(props.items)}
      symbol={props.symbol ?? DEFAULT_SYMBOL}
      placeholder={props.placeholder}
      title={props.title ?? null}
      class={props.class}
      style={props.style}
      testID={props.testID}
      onSelect={(event) => props.onSelect?.({ index: event.value.index, child: event.value.child ?? null })}
    />
  );
}

function ChildRow(props: { child: ActionMenuChild; onSelect: () => void }) {
  if (props.child.checked === undefined) {
    return <MenuItem onSelect={() => props.onSelect()}>{props.child.title}</MenuItem>;
  }
  return (
    <MenuCheckboxItem checked={props.child.checked} onSelect={() => props.onSelect()}>
      {props.child.title}
    </MenuCheckboxItem>
  );
}

function ItemRow(props: { item: ActionMenuItem; index: number; onSelect?: (choice: ActionMenuChoice) => void }) {
  const children = props.item.children ?? [];
  if (children.length > 0) {
    return (
      <MenuSub>
        <MenuSubTrigger>{props.item.title}</MenuSubTrigger>
        <MenuSubContent>
          <Each of={children}>
            {(child, at) => (
              <ChildRow child={child()} onSelect={() => props.onSelect?.({ index: props.index, child: at() })} />
            )}
          </Each>
        </MenuSubContent>
      </MenuSub>
    );
  }
  if (props.item.checked !== undefined) {
    return (
      <MenuCheckboxItem
        checked={props.item.checked}
        destructive={props.item.destructive}
        onSelect={() => props.onSelect?.({ index: props.index, child: null })}
      >
        {props.item.title}
      </MenuCheckboxItem>
    );
  }
  return (
    <MenuItem
      destructive={props.item.destructive}
      onSelect={() => props.onSelect?.({ index: props.index, child: null })}
    >
      {props.item.title}
    </MenuItem>
  );
}

function FallbackActionMenu(props: NativeActionMenuProps) {
  return (
    <Menu>
      <MenuTrigger
        size="icon"
        variant={props.variant ?? "ghost"}
        icon={symbolIcon(props.symbol ?? DEFAULT_SYMBOL, props.icon)}
        accessibilityLabel={props.label}
        class={props.class}
        style={props.style}
        testID={props.testID}
      />
      <MenuContent>
        <If when={props.title}>
          <MenuLabel>{props.title}</MenuLabel>
        </If>
        <Each of={props.items}>
          {(item, index) => <ItemRow item={item()} index={index()} onSelect={props.onSelect} />}
        </Each>
      </MenuContent>
    </Menu>
  );
}

export function NativeActionMenu(props: NativeActionMenuProps) {
  if (onApple) return <AppleActionMenu {...props} />;
  return <FallbackActionMenu {...props} />;
}
