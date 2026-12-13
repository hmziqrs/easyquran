import { EqI18n } from "eq-native";

import { I18nStore } from "../../stores/app";

export type CopyArgs = Readonly<Record<string, string | number>>;

function fill(template: string, args: CopyArgs): string {
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = args[name];
    if (value === undefined) return whole;
    return String(value);
  });
}

export function trArgs(key: string, fallback: string, args: CopyArgs): string {
  if (!EqI18n.has(key)) return fill(fallback, args);
  return EqI18n.tArgs(I18nStore.locale(), key, { ...args });
}
